//! Semantics: collection: call/callee and qualified-name walks
//! (split from `collect_expr.rs` for the line cap;).
use super::collect_visit::CollectVisitor;
use super::core::{Use, UseKind};
use super::super_context::SuperPos;
use super::symbols::ScopeKind;
use super::util::after_dot;
use ash_asc_parser::ast::{Expr, ExprKind, SelectorKind};

impl CollectVisitor<'_> {
    /// Call-callee collection: the usage analysis behind strict-method errors.
    /// Bare `f(args)` records a [`UseKind::BareCall`]; `recv.m(args)` records a
    /// [`UseKind::MethodCall`] with a known receiver; other shapes collect plainly.
    pub(crate) fn collect_call_callee(&mut self, callee: &Expr) {
        let file = self.file;
        let scope = self.scope;
        match &callee.kind {
            ExprKind::Ident(name) => {
                self.resolver.uses.push(Use {
                    path: name.to_string(),
                    span: callee.span,
                    scope,
                    kind: UseKind::BareCall,
                    receiver: None,
                    node: None,
                    file,
                });
            }
            ExprKind::Member { base, selector } => {
                // A bare receiver (`Helper` in `Helper.run()`) is a call
                // base, not a load: the reference records no edge for it.
                if let ExprKind::Ident(name) = &base.kind {
                    self.resolver.uses.push(Use {
                        path: name.to_string(),
                        span: base.span,
                        scope,
                        kind: UseKind::CallBase,
                        receiver: None,
                        node: None,
                        file,
                    });
                } else if !self.resolver.note_static_call_receiver(file, scope, base) {
                    // A `super` call base reports its context error
                    // once (`super.m()` in a static member).
                    let prev = std::mem::replace(&mut self.resolver.super_pos, SuperPos::CallBase);
                    self.collect_expr(base);
                    self.resolver.super_pos = prev;
                }
                let method = match &selector.kind {
                    // The selector span starts at the `.`; the reference
                    // method-call errors point at the method name.
                    SelectorKind::Name(name) => Some((name.to_string(), after_dot(selector.span))),
                    SelectorKind::Qualified(q) if q.computed.is_none() => {
                        q.name.map(|name| (name.to_string(), selector.span))
                    }
                    _ => None,
                };
                if let Some((name, span)) = method {
                    // The qualifier side (`ns::m()`) still resolves as a
                    // qualifier; other selectors collect plainly below.
                    if let SelectorKind::Qualified(q) = &selector.kind {
                        self.collect_qualified(q);
                    }
                    self.resolver.uses.push(Use {
                        path: name,
                        span,
                        scope,
                        kind: UseKind::MethodCall,
                        receiver: self.resolver.load_receiver_static(scope, base),
                        node: None,
                        file,
                    });
                } else {
                    self.collect_selector(selector);
                }
            }
            // Direct `super(...)` callee: the statement form
            // (`SuperStatementNode`, valid only in a direct
            // constructor body).
            ExprKind::Super => {
                let prev = std::mem::replace(&mut self.resolver.super_pos, SuperPos::StmtCall);
                self.collect_expr(callee);
                self.resolver.super_pos = prev;
            }
            _ => self.collect_expr(callee),
        }
    }

    /// Statically-known receiver for `recv.m()`, or `None` when the
    /// receiver shape is unknowable (`super`, complex expressions).
    /// Bare identifiers record a [`Receiver::Local`]: the binding (class
    /// name vs. `var`/`param` declared type) is resolved at check time,
    /// when every `add_source` has run. Mirrors the Java guard: only a
    /// non-dynamic base with a known type can produce
    /// `kError_Strict_UndefinedMethod`.
    /// `new` expressions: the callee collects like a bare call.
    pub(crate) fn collect_new_callee(&mut self, callee: &Expr, args: &[Expr]) {
        let file = self.file;
        let scope = self.scope;
        // Only bare identifiers take this path; member shapes
        // (`new o.C(…)`, `new Vector.<T>(…)`) collect as before.
        if let ExprKind::Ident(name) = &callee.kind {
            self.resolver.uses.push(Use {
                path: name.to_string(),
                span: callee.span,
                scope,
                kind: UseKind::NewCall,
                receiver: None,
                node: None,
                file,
            });
        } else {
            self.collect_expr(callee);
        }
        for a in args {
            self.collect_expr(a);
        }
    }

    /// Filter predicates (`.(cond)`) evaluate per iterated node, so bare
    /// names inside are dynamically scoped — collect them in a `with`-like
    /// scope where every load resolves (same rule as `with` bodies).
    pub(crate) fn collect_filter(&mut self, conds: &[Expr]) {
        let file = self.file;
        let scope = self.scope;
        let dynamic = self.resolver.push_scope(ScopeKind::With, scope, None, file);
        let saved_scope = self.scope;
        self.scope = dynamic;
        for e in conds {
            self.collect_expr(e);
        }
        self.scope = saved_scope;
    }

    /// `new` expressions: the callee collects like a bare call.
    pub(crate) fn collect_qualified(&mut self, q: &ash_asc_parser::ast::Qualified) {
        let file = self.file;
        let scope = self.scope;
        if let Some(qual) = &q.qualifier {
            if let ExprKind::Ident(name) = &qual.kind {
                self.resolver.uses.push(Use {
                    path: name.to_string(),
                    span: qual.span,
                    scope,
                    kind: UseKind::NamespaceQualifier,
                    receiver: None,
                    node: None,
                    file,
                });
            } else {
                self.collect_expr(qual);
            }
        }
        if let Some(computed) = &q.computed {
            self.collect_expr(computed);
        }
    }
}
