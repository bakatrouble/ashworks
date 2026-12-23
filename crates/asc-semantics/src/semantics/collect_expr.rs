//! Semantics: Collection: expressions, selectors, types.

use super::collect_visit::CollectVisitor;
use super::core::{Receiver, Resolver, Use, UseKind};
use super::super_context::SuperPos;
use super::symbols::{ItemInfo, ScopeId};
use super::util::classes_and_interfaces;
use ash_asc_parser::ast::{Expr, ExprKind, Selector, SelectorKind, Stmt, StmtKind, TypeRef};

impl CollectVisitor<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression kind mirroring the collection walk"
    )]
    pub(crate) fn collect_expr(&mut self, expr: &Expr) {
        let file = self.file;
        let scope = self.scope;
        match &expr.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::Undefined
            | ExprKind::NaN
            | ExprKind::DecimalNaN
            | ExprKind::Decimal(_)
            | ExprKind::RawText(_)
            | ExprKind::Placeholder(_)
            | ExprKind::This => {}
            ExprKind::PseudoCall { args, .. } => {
                for a in args {
                    self.collect_expr(a);
                }
            }
            ExprKind::Super => self.resolver.note_super_expr(file, scope, expr),
            ExprKind::Xml { root, .. } => {
                for e in root.holes() {
                    self.collect_expr(e);
                }
            }
            ExprKind::Vector { ty, items } => {
                self.resolver.collect_type(file, scope, ty, UseKind::Type);
                for i in items {
                    self.collect_expr(i);
                }
            }
            ExprKind::Box(e)
            | ExprKind::ToObject(e)
            | ExprKind::Coerce { expr: e, .. }
            | ExprKind::Delete(e)
            | ExprKind::Void(e) => {
                self.collect_expr(e);
            }
            ExprKind::Unary { op, operand } => {
                // Increment/decrement operands are store targets:
                // a `super` head there reports its context error
                // once (`FlowAnalyzer.java:5791-5802` over the
                // operand's `super` base, reference-probed).
                use ash_asc_parser::ast::UnOp;
                if matches!(
                    op,
                    UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec
                ) {
                    self.resolver
                        .note_increment_operand(file, scope, operand, *op);
                    let prev = std::mem::replace(&mut self.resolver.super_pos, SuperPos::Store);
                    self.collect_expr(operand);
                    self.resolver.super_pos = prev;
                } else {
                    self.collect_expr(operand);
                }
            }
            ExprKind::Iterator(it) => {
                self.collect_expr(&it.object);
                self.collect_expr(&it.index);
            }
            ExprKind::Array(items) | ExprKind::Paren(items) => {
                for i in items {
                    self.collect_expr(i);
                }
            }
            ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.collect_expr(v);
                }
            }
            ExprKind::Function(f) => {
                self.collect_stmt(&Stmt::new(StmtKind::Function((**f).clone())));
            }
            ExprKind::Ident(name) => {
                self.resolver.uses.push(Use {
                    path: name.to_string(),
                    span: expr.span,
                    scope,
                    kind: UseKind::Load,
                    receiver: None,
                    node: Some(expr.id),
                    file,
                });
            }
            ExprKind::Member { .. } => {
                self.collect_member_expr(expr, true);
            }
            ExprKind::Qualified(q) => self.collect_qualified(q),
            ExprKind::Call { callee, args } => {
                self.collect_call_callee(callee);
                for a in args {
                    self.collect_expr(a);
                }
            }
            ExprKind::New { callee, args } => self.collect_new(callee, args),
            ExprKind::Assign { op, target, value } => {
                self.collect_assign_target(target, value, *op != ash_asc_parser::ast::AssignOp::Eq);
                self.collect_expr(value);
                self.resolver
                    .note_compound_this_member(file, scope, *op, target);
            }
            ExprKind::Binary { left, right, .. } => {
                self.collect_expr(left);
                self.collect_expr(right);
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.collect_expr(cond);
                self.collect_expr(then_branch);
                self.collect_expr(else_branch);
            }
            ExprKind::As { value, ty } => {
                self.collect_expr(value);
                self.resolver
                    .collect_cast_type(file, scope, ty, UseKind::CastAs);
            }
            ExprKind::Is { value, ty } => {
                self.collect_expr(value);
                self.resolver
                    .collect_cast_type(file, scope, ty, UseKind::CastIs);
            }
            ExprKind::InstanceOf { value, ty } => {
                self.collect_expr(value);
                self.resolver
                    .collect_cast_type(file, scope, ty, UseKind::CastInstanceOf);
            }
        }
    }

    /// Call-callee collection: the usage analysis behind strict-method errors.
    /// Bare `f(args)` records a [`UseKind::BareCall`]; `recv.m(args)` records a
    /// [`UseKind::MethodCall`] with a known receiver; other shapes collect plainly.
    /// Dotted name of a plain identifier chain whose head is not a
    /// local binding (`com.rsl.MyFactory`, `spark.skins.spark.Skin`),
    /// or whose proper prefix is a known package even when the head
    /// binds (parse-time compound folding, below). ASC folds such
    /// a chain into a qualified identifier when the
    /// compound name is known (`NodeFactory.java:1328-1384`); the
    pub(crate) fn collect_selector(&mut self, selector: &Selector) {
        self.collect_selector_kind(&selector.kind, false);
    }

    /// One selector level; `nested` tells a `..` inside a `..` (kept silent,
    /// mirroring the single-level descendants walk) from a top-level one.
    fn collect_selector_kind(&mut self, kind: &SelectorKind, nested: bool) {
        let file = self.file;
        let scope = self.scope;
        match kind {
            SelectorKind::Descendants(inner) if !nested => {
                self.collect_selector_kind(inner, true);
            }
            SelectorKind::NullCond(inner) => self.collect_selector_kind(inner, nested),
            SelectorKind::Name(_) | SelectorKind::Descendants(_) => {}
            SelectorKind::Computed(e) => self.collect_expr(e),
            SelectorKind::Qualified(q) => self.collect_qualified(q),
            SelectorKind::Filter(es) => self.collect_filter(es),
            SelectorKind::ApplyType(tys) => {
                for t in tys {
                    self.resolver.collect_type(file, scope, t, UseKind::Type);
                }
            }
        }
    }
}

impl Resolver {
    /// Statically-known receiver for `recv.m()`, or `None` when the
    /// receiver shape is unknowable (`super`, complex expressions).
    /// Bare identifiers record a [`Receiver::Local`]: the binding (class
    /// name vs. `var`/`param` declared type) is resolved at check time,
    /// when every `add_source` has run. Mirrors the Java guard: only a
    /// non-dynamic base with a known type can produce
    /// `kError_Strict_UndefinedMethod`.
    pub(crate) fn receiver_static(&self, scope: ScopeId, base: &Expr) -> Option<Receiver> {
        match &base.kind {
            ExprKind::This => self.enclosing.last().map(|ctx| Receiver::This {
                scope,
                class_name: ctx.name,
            }),
            ExprKind::Ident(name) => Some(Receiver::Local { scope, name: *name }),
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => Some(Receiver::Class(
                    ash_asc_parser::ast::QNameRef::single(*name),
                )),
                _ => None,
            },
            _ => None,
        }
    }

    /// Find class/interface member info for a simple name defined in the
    /// use's own file (cross-file same-name classes overwrite each other).
    /// Same package first, then any package.
    pub(crate) fn find_class_in_file(
        &self,
        name: &str,
        scope: ScopeId,
        file: usize,
    ) -> Option<&ItemInfo> {
        if let Some(pkg) = self.scopes[scope.0].package.clone()
            && let Some(info) = self
                .packages
                .get(&pkg)
                .and_then(|symbols| classes_and_interfaces(symbols, name))
            && info.file == file
        {
            return Some(info);
        }
        // Any-package fallback: smallest fqname wins (`packages`
        // iteration order is per-process random, so a first-match
        // `find_map` would pick among same-file rivals randomly).
        let mut best: Option<&ItemInfo> = None;
        for symbols in self.packages.values() {
            if let Some(info) =
                classes_and_interfaces(symbols, name).filter(|info| info.file == file)
                && best.is_none_or(|held| info.fqname < held.fqname)
            {
                best = Some(info);
            }
        }
        best
    }

    /// Filter predicates (`.(cond)`) evaluate per iterated node, so bare
    /// names inside are dynamically scoped — collect them in a `with`-like
    /// scope where every load resolves (same rule as `with` bodies).
    /// Dotted name of a plain identifier chain whose head is not a
    /// local binding (`com.rsl.MyFactory`, `spark.skins.spark.Skin`),
    /// or whose proper prefix is a known package even when the head
    /// binds (parse-time compound folding, below). ASC folds such
    /// a chain into a qualified identifier when the
    /// compound name is known (`NodeFactory.java:1328-1384`); the
    /// dependency query then keeps only chains naming a known
    /// definition (catalog/package table), so unknown chains record
    /// nothing (`As3Compiler.java:606-609` transfers runtime-resolved
    /// names to `unit.expressions`). `None` for anything else.
    pub(crate) fn qualified_chain(&self, scope: ScopeId, expr: &Expr) -> Option<String> {
        let mut parts = Vec::new();
        let mut current = expr;
        loop {
            match &current.kind {
                ExprKind::Member { base, selector } => {
                    let SelectorKind::Name(name) = &selector.kind else {
                        return None;
                    };
                    parts.push(name.to_string());
                    current = base;
                }
                ExprKind::Ident(head) => {
                    parts.push(head.to_string());
                    break;
                }
                _ => return None,
            }
        }
        parts.reverse();
        let head = parts.first().cloned().unwrap_or_default();
        if !self.binds_name(scope, &head) {
            return Some(parts.join("."));
        }
        // Bound head: Java still folds the chain when a proper
        // dotted prefix is a known package — `NodeFactory` folds
        // compound names at parse time from the seeded
        // `compound_names` set (`NodeFactory.java:1328-1384`),
        // before member/binding resolution, so a same-named
        // member (`var spark` in the document class) does not
        // turn `spark.components.RadioButtonGroup` into a member
        // chain. Regression: spark-radiobutton NO-OUTPUT after
        // 3dcfd9454 mapped factory `var temp` lines.
        if parts.len() >= 3 && self.compound_prefix_known(scope, &parts) {
            return Some(parts.join("."));
        }
        None
    }

    pub(crate) fn collect_type(
        &mut self,
        file: usize,
        scope: ScopeId,
        ty: &TypeRef,
        kind: UseKind,
    ) {
        if !ty.is_star() && !ty.is_void() {
            self.uses.push(Use {
                path: ty.head(),
                span: ty.span,
                scope,
                kind,
                receiver: None,
                node: None,
                file,
            });
        }
        for a in ty.args() {
            self.collect_type(file, scope, a, UseKind::Type);
        }
    }
}
