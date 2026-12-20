//! Semantics: collection of member loads (`recv.prop`) and shared
//! receiver-chain classification for loads, calls, and stores.

use super::collect_visit::CollectVisitor;
use super::core::{Receiver, Resolver, Use, UseKind};
use super::symbols::{BindingKind, ScopeId};
use super::util::after_dot;
use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{Expr, ExprKind, SelectorKind, UNNUMBERED_NODE};

impl CollectVisitor<'_> {
    /// Collect one member expression: shared notes/selector collection
    /// plus, for value loads, a [`UseKind::LoadMember`] use.
    pub(crate) fn collect_member_expr(&mut self, expr: &Expr, record_load: bool) {
        let file = self.file;
        let scope = self.scope;
        let ExprKind::Member { base, selector } = &expr.kind else {
            return;
        };
        // A plain chain (unbound head, name selectors) folds to one
        // dotted load; recording the head load separately would
        // double-diagnose the undefined head (master semantics).
        if record_load {
            if self.resolver.note_qualified_chain(file, scope, expr) {
                return;
            }
        } else {
            self.resolver.note_qualified_chain(file, scope, expr);
        }
        // Plain `=` stores record no load (see `collect_assign_target`):
        // a `this.` store target notes the store-side kind, whose
        // check accepts a setter-only trait (`this.mxmlContent = …`
        // over Group's setter-only trait) instead of demanding a GET
        // slot. Compound stores and value loads keep the load pair.
        let kind = if record_load {
            UseKind::MemberAccess
        } else {
            UseKind::StoreMemberAccess
        };
        self.resolver
            .note_this_member_access(file, scope, base, selector, kind);
        if record_load && !matches!(base.kind, ExprKind::This) {
            self.resolver.note_member_load(file, scope, base, selector);
        }
        if let ExprKind::Ident(_) = &base.kind {
            self.resolver.note_member_base(file, base.id);
        }
        self.collect_expr(base);
        self.collect_selector(selector);
    }
}

impl Resolver {
    /// Mark `node` (a bare identifier expression) as a
    /// member-expression base in the dense per-file table.
    pub(crate) fn note_member_base(&mut self, file: usize, node: NodeId) {
        // `UNNUMBERED_NODE` (0) is shared by every hand-built node in
        // a file; keying on it would collide unrelated bases, so such
        // entries are never recorded (`add_source` numbers first).
        if node == UNNUMBERED_NODE {
            return;
        }
        if self.member_bases.len() <= file {
            self.member_bases.resize_with(file + 1, Vec::new);
        }
        let row = &mut self.member_bases[file];
        let index = node.get() as usize;
        if row.len() <= index {
            row.resize(index + 1, false);
        }
        row[index] = true;
    }

    /// Whether `node` was recorded as a member-expression base.
    pub(crate) fn is_member_base(&self, file: usize, node: Option<NodeId>) -> bool {
        let Some(node) = node else { return false };
        if node == UNNUMBERED_NODE {
            return false;
        }
        self.member_bases
            .get(file)
            .and_then(|row| row.get(node.get() as usize))
            .copied()
            .unwrap_or(false)
    }

    pub(crate) fn note_member_load(
        &mut self,
        file: usize,
        scope: ScopeId,
        base: &Expr,
        selector: &ash_asc_parser::ast::Selector,
    ) {
        if let SelectorKind::Name(name) = &selector.kind
            && let Some(receiver) = self.load_receiver_static(scope, base)
        {
            self.uses.push(Use {
                path: name.to_string(),
                span: after_dot(selector.span),
                scope,
                kind: UseKind::LoadMember,
                receiver: Some(receiver),
                node: None,
                file,
            });
        }
    }

    /// Record a plain dotted chain as one qualified load (see
    /// `qualified_chain` in `collect_expr.rs` for the fold rule).
    pub(crate) fn note_qualified_chain(
        &mut self,
        file: usize,
        scope: ScopeId,
        expr: &Expr,
    ) -> bool {
        if let Some(path) = self.qualified_chain(scope, expr) {
            self.uses.push(Use {
                path,
                span: expr.span,
                scope,
                kind: UseKind::Load,
                receiver: None,
                node: Some(expr.id),
                file,
            });
            return true;
        }
        false
    }

    /// Whether any proper dotted prefix of `parts` (at least head +
    /// one segment) names a known package: a compilation package,
    /// a wildcard-import package, or an explicit import's package
    /// chain — the port-side image of Java's parse-time
    /// `compound_names` seeding from package/import identifiers
    /// (`NodeFactory.java:1599,1620` accumulate each package
    /// identifier string as it is parsed).
    pub(crate) fn compound_prefix_known(&self, scope: ScopeId, parts: &[String]) -> bool {
        // Every proper prefix with at least head + one segment.
        for end in 2..parts.len() {
            let prefix = parts[..end].join(".");
            let dotted = format!("{prefix}.");
            let under = |pkg: &str| pkg == prefix || pkg.starts_with(&dotted);
            if self.packages.keys().any(|pkg| under(pkg)) {
                return true;
            }
            let mut current = Some(scope);
            while let Some(id) = current {
                let s = &self.scopes[id.0];
                if s.wildcards.iter().any(|w| under(&w.package)) {
                    return true;
                }
                if s.names.values().any(|b| {
                    matches!(&b.kind, BindingKind::Import { path, .. }
                        if under(&path.replace(':', ".")))
                }) {
                    return true;
                }
                current = s.parent;
            }
        }
        false
    }

    /// Receiver chain for a load/call base. `super` (the enclosing
    /// class's base instance) is recorded here and on the store
    /// path alike. Plain member segments and casts type the final
    /// segment from the declared member type.
    pub(crate) fn load_receiver_static(&self, scope: ScopeId, base: &Expr) -> Option<Receiver> {
        self.member_receiver_static(scope, base, true)
    }

    pub(crate) fn assign_receiver_static(&self, scope: ScopeId, base: &Expr) -> Option<Receiver> {
        // `super.prop = …` is an ordinary member store through the
        // enclosing class's base instance (`ConstantEvaluator.java:
        // 841-1018` looks up the SET slot on `super`'s base); record
        // the same `Receiver::Super` the load/call path records so
        // the shared slot check diagnoses it. A static-method `super`
        // stays silent via `receiver_base_type`'s depth gate.
        self.member_receiver_static(scope, base, true)
    }

    fn member_receiver_static(
        &self,
        scope: ScopeId,
        base: &Expr,
        allow_super: bool,
    ) -> Option<Receiver> {
        if let Some(path) = self.qualified_chain(scope, base) {
            return Some(Receiver::StaticClass(
                ash_asc_parser::ast::QNameRef::from_dotted(&path),
            ));
        }
        match &base.kind {
            ExprKind::Super => {
                if !allow_super {
                    return None;
                }
                self.enclosing.last().map(|ctx| Receiver::Super {
                    scope,
                    class_name: ctx.name,
                })
            }
            ExprKind::Member {
                base: inner,
                selector,
            } => {
                let SelectorKind::Name(name) = &selector.kind else {
                    return None;
                };
                Some(Receiver::Member {
                    scope,
                    base: Box::new(self.member_receiver_static(scope, inner, allow_super)?),
                    name: *name,
                })
            }
            ExprKind::As { ty, .. } => Some(Receiver::Cast(ty.clone())),
            ExprKind::Paren(exprs) if exprs.len() == 1 => {
                self.member_receiver_static(scope, &exprs[0], allow_super)
            }
            ExprKind::Call { callee, args } if args.len() == 1 => {
                self.call_cast_receiver(scope, callee)
            }
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => Some(Receiver::Class(
                    ash_asc_parser::ast::QNameRef::single(*name),
                )),
                _ => self
                    .qualified_chain(scope, callee)
                    .map(|p| Receiver::Class(ash_asc_parser::ast::QNameRef::from_dotted(&p))),
            },
            _ => self.receiver_static(scope, base),
        }
    }

    /// Class-call cast receiver (`T(x)` / `pkg.T(x)`): the callee must
    /// name a class in scope (a class/interface binding or an import),
    /// or a dotted package chain whose head is unbound or class-like.
    fn call_cast_receiver(&self, scope: ScopeId, callee: &Expr) -> Option<Receiver> {
        match &callee.kind {
            ExprKind::Ident(name) => {
                let (_, kind) = self.binding_scope_of(scope, name)?;
                matches!(
                    kind,
                    BindingKind::Class | BindingKind::Interface | BindingKind::Import { .. }
                )
                .then(|| {
                    Receiver::Cast(ash_asc_parser::ast::TypeRef::named(
                        ash_asc_parser::ast::QNameRef::single(*name),
                        callee.span,
                    ))
                })
            }
            ExprKind::Member { .. } => {
                let mut parts: Vec<ash_ids::Symbol> = Vec::new();
                let mut current = callee;
                loop {
                    match &current.kind {
                        ExprKind::Member { base, selector } => {
                            let SelectorKind::Name(name) = &selector.kind else {
                                return None;
                            };
                            parts.push(*name);
                            current = base;
                        }
                        ExprKind::Ident(head) => {
                            parts.push(*head);
                            break;
                        }
                        _ => return None,
                    }
                }
                let head = *parts.last()?;
                if let Some((_, kind)) = self.binding_scope_of(scope, head.as_str())
                    && !matches!(
                        kind,
                        BindingKind::Class | BindingKind::Interface | BindingKind::Import { .. }
                    )
                {
                    return None;
                }
                parts.reverse();
                Some(Receiver::Cast(ash_asc_parser::ast::TypeRef::named(
                    ash_asc_parser::ast::QNameRef::from_segments(parts),
                    callee.span,
                )))
            }
            _ => None,
        }
    }
}
