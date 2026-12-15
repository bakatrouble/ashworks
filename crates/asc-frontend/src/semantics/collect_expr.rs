//! Semantics: Collection: expressions, selectors, types.

use super::core::{Receiver, Resolver, Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ItemInfo, ScopeId, ScopeKind, Severity};
use super::util::{after_dot, classes_and_interfaces};
use crate::ast::{Expr, ExprKind, Selector, SelectorKind, Stmt, TypeExpression, XmlPart};
use crate::diag::AscCode;

impl Resolver {
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per expression kind mirroring the collection walk"
    )]
    pub(crate) fn collect_expr(&mut self, file: usize, scope: ScopeId, expr: &Expr) {
        match &expr.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::This
            | ExprKind::Super => {}
            ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let XmlPart::Expr(e) = p {
                        self.collect_expr(file, scope, e);
                    }
                }
            }
            ExprKind::Vector { ty, items } => {
                self.collect_type(file, scope, ty, UseKind::Type);
                for i in items {
                    self.collect_expr(file, scope, i);
                }
            }
            ExprKind::Box(e)
            | ExprKind::ToObject(e)
            | ExprKind::Coerce { expr: e, .. }
            | ExprKind::Delete(e)
            | ExprKind::Void(e)
            | ExprKind::Unary { operand: e, .. } => {
                self.collect_expr(file, scope, e);
            }
            ExprKind::Iterator(it) => {
                self.collect_expr(file, scope, &it.object);
                self.collect_expr(file, scope, &it.index);
            }
            ExprKind::Array(items) | ExprKind::Paren(items) => {
                for i in items {
                    self.collect_expr(file, scope, i);
                }
            }
            ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.collect_expr(file, scope, v);
                }
            }
            ExprKind::Function(f) => self.collect_stmt(file, scope, &Stmt::Function((**f).clone())),
            ExprKind::Ident(name) => {
                self.uses.push(Use {
                    path: name.clone(),
                    span: expr.span,
                    scope,
                    kind: UseKind::Load,
                    receiver: None,
                    file,
                });
            }
            ExprKind::Member { base, selector } => {
                self.note_qualified_chain(file, scope, expr);
                self.note_this_member_access(file, scope, base, selector);
                if let ExprKind::Ident(_) = &base.kind {
                    self.note_member_base(file, base.span);
                }
                self.collect_expr(file, scope, base);
                self.collect_selector(file, scope, selector);
            }
            ExprKind::Qualified(q) => self.collect_qualified(file, scope, q),
            ExprKind::Call { callee, args } => {
                self.collect_call_callee(file, scope, callee);
                for a in args {
                    self.collect_expr(file, scope, a);
                }
            }
            ExprKind::New { callee, args } => self.collect_new(file, scope, callee, args),
            ExprKind::Assign { op, target, value } => {
                self.collect_assign_target(
                    file,
                    scope,
                    target,
                    value,
                    *op != crate::ast::AssignOp::Eq,
                );
                self.collect_expr(file, scope, value);
                self.note_compound_this_member(file, scope, *op, target);
            }
            ExprKind::Binary { left, right, .. } => {
                self.collect_expr(file, scope, left);
                self.collect_expr(file, scope, right);
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.collect_expr(file, scope, cond);
                self.collect_expr(file, scope, then_branch);
                self.collect_expr(file, scope, else_branch);
            }
            ExprKind::As { value, ty }
            | ExprKind::Is { value, ty }
            | ExprKind::InstanceOf { value, ty } => {
                self.collect_expr(file, scope, value);
                self.collect_type(file, scope, ty, UseKind::Type);
            }
        }
    }

    /// Call-callee collection: the usage analysis behind strict-method errors.
    /// Bare `f(args)` records a [`UseKind::BareCall`]; `recv.m(args)` records a
    /// [`UseKind::MethodCall`] with a known receiver; other shapes collect plainly.
    pub(crate) fn collect_call_callee(&mut self, file: usize, scope: ScopeId, callee: &Expr) {
        match &callee.kind {
            ExprKind::Ident(name) => {
                self.uses.push(Use {
                    path: name.clone(),
                    span: callee.span,
                    scope,
                    kind: UseKind::BareCall,
                    receiver: None,
                    file,
                });
            }
            ExprKind::Member { base, selector } => {
                // A bare receiver (`Helper` in `Helper.run()`) is a call
                // base, not a load: the reference records no edge for it.
                if let ExprKind::Ident(name) = &base.kind {
                    self.uses.push(Use {
                        path: name.clone(),
                        span: base.span,
                        scope,
                        kind: UseKind::CallBase,
                        receiver: None,
                        file,
                    });
                } else if !self.note_static_call_receiver(file, scope, base) {
                    self.collect_expr(file, scope, base);
                }
                let method = match &selector.kind {
                    // The selector span starts at the `.`; the reference
                    // method-call errors point at the method name.
                    SelectorKind::Name(name) => Some((name.clone(), after_dot(selector.span))),
                    SelectorKind::Qualified(q) if q.computed.is_none() => {
                        q.name.clone().map(|name| (name, selector.span))
                    }
                    _ => None,
                };
                if let Some((name, span)) = method {
                    // The qualifier side (`ns::m()`) still resolves as a
                    // qualifier; other selectors collect plainly below.
                    if let SelectorKind::Qualified(q) = &selector.kind {
                        self.collect_qualified(file, scope, q);
                    }
                    self.uses.push(Use {
                        path: name,
                        span,
                        scope,
                        kind: UseKind::MethodCall,
                        receiver: self.receiver_static(scope, base),
                        file,
                    });
                } else {
                    self.collect_selector(file, scope, selector);
                }
            }
            _ => self.collect_expr(file, scope, callee),
        }
    }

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
                class_name: ctx.name.clone(),
            }),
            ExprKind::Ident(name) => Some(Receiver::Local {
                scope,
                name: name.clone(),
            }),
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => Some(Receiver::Class(name.clone())),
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
        self.packages.values().find_map(|symbols| {
            classes_and_interfaces(symbols, name).filter(|info| info.file == file)
        })
    }

    /// Filter predicates (`.(cond)`) evaluate per iterated node, so bare
    /// names inside are dynamically scoped — collect them in a `with`-like
    /// scope where every load resolves (same rule as `with` bodies).
    pub(crate) fn collect_filter(&mut self, file: usize, scope: ScopeId, conds: &[Expr]) {
        let dynamic = self.push_scope(ScopeKind::With, scope, None);
        for e in conds {
            self.collect_expr(file, dynamic, e);
        }
    }

    /// `new` expressions: the callee collects like a bare call.
    fn collect_new(&mut self, file: usize, scope: ScopeId, callee: &Expr, args: &[Expr]) {
        // Only bare identifiers take this path; member shapes
        // (`new o.C(…)`, `new Vector.<T>(…)`) collect as before.
        if let ExprKind::Ident(name) = &callee.kind {
            self.uses.push(Use {
                path: name.clone(),
                span: callee.span,
                scope,
                kind: UseKind::NewCall,
                receiver: None,
                file,
            });
        } else {
            self.collect_expr(file, scope, callee);
        }
        for a in args {
            self.collect_expr(file, scope, a);
        }
    }

    /// Assignment targets: sloppy-mode globals bind in the file scope.
    fn collect_assign_target(
        &mut self,
        file: usize,
        scope: ScopeId,
        target: &Expr,
        value: &Expr,
        compound: bool,
    ) {
        // Assigning to an undeclared bare name creates a global instead of
        // failing. Bind it in the file scope so later loads resolve; the
        // store itself is silent in non-strict mode. In strict mode the
        // reference reports the undefined target (`ConstantEvaluator.java:
        // 1307-1316`): record the use and decide at finish, when hoisted
        // declarations are bound.
        if let ExprKind::Ident(name) = &target.kind {
            // Assigning to a `const` binding is a strict error (the store
            // still narrows). The reference points at the assigned value.
            self.check_const_assign(file, scope, name, value.span);
            let global = self.file_scope_of(scope);
            if !self.resolve_name_real(scope, name) {
                self.uses.push(Use {
                    path: name.clone(),
                    span: target.span,
                    scope,
                    kind: if compound {
                        UseKind::AssignTargetCompound
                    } else {
                        UseKind::AssignTarget
                    },
                    receiver: None,
                    file,
                });
                self.bind(global, name, BindingKind::Var, target.span);
                self.implicit_globals.insert((global, name.clone()));
            }
            let inferred = self.infer_value_type(scope, value);
            self.narrow_flow(scope, name, inferred);
        } else if matches!(
            target.kind,
            ExprKind::Ident(_) | ExprKind::Member { .. } | ExprKind::Qualified(_)
        ) {
            self.collect_expr(file, scope, target);
        } else {
            // `8 >>>= 1`: non-reference target (`kError_AssignmentToNonRefVar`).
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: "Cannot assign to a non-reference value.".to_string(),
                span: target.span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
            self.collect_expr(file, scope, target);
        }
    }

    pub(crate) fn note_qualified_chain(&mut self, file: usize, scope: ScopeId, expr: &Expr) {
        if let Some(path) = self.qualified_chain(scope, expr) {
            self.uses.push(Use {
                path,
                span: expr.span,
                scope,
                kind: UseKind::QualifiedLoad,
                receiver: None,
                file,
            });
        }
    }

    /// Dotted name of a plain identifier chain whose head is not a
    /// local binding (`com.rsl.MyFactory`, `spark.skins.spark.Skin`).
    /// ASC folds such a chain into a qualified identifier when the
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
                    parts.push(name.clone());
                    current = base;
                }
                ExprKind::Ident(head) => {
                    if self.binds_name(scope, head) {
                        return None;
                    }
                    parts.push(head.clone());
                    break;
                }
                _ => return None,
            }
        }
        parts.reverse();
        Some(parts.join("."))
    }

    pub(crate) fn collect_selector(&mut self, file: usize, scope: ScopeId, selector: &Selector) {
        self.collect_selector_kind(file, scope, &selector.kind, false);
    }

    /// One selector level; `nested` tells a `..` inside a `..` (kept silent,
    /// mirroring the single-level descendants walk) from a top-level one.
    fn collect_selector_kind(
        &mut self,
        file: usize,
        scope: ScopeId,
        kind: &SelectorKind,
        nested: bool,
    ) {
        match kind {
            SelectorKind::Descendants(inner) if !nested => {
                self.collect_selector_kind(file, scope, inner, true);
            }
            SelectorKind::Name(_) | SelectorKind::Descendants(_) => {}
            SelectorKind::Computed(e) => self.collect_expr(file, scope, e),
            SelectorKind::Qualified(q) => self.collect_qualified(file, scope, q),
            SelectorKind::Filter(es) => self.collect_filter(file, scope, es),
            SelectorKind::ApplyType(tys) => {
                for t in tys {
                    self.collect_type(file, scope, t, UseKind::Type);
                }
            }
        }
    }

    pub(crate) fn collect_type(
        &mut self,
        file: usize,
        scope: ScopeId,
        ty: &TypeExpression,
        kind: UseKind,
    ) {
        if !ty.is_star() && ty.base != "void" {
            self.uses.push(Use {
                path: ty.base.clone(),
                span: ty.span,
                scope,
                kind,
                receiver: None,
                file,
            });
        }
        for a in &ty.args {
            self.collect_type(file, scope, a, UseKind::Type);
        }
    }
}
