//! Semantics: collection: assignment targets (sloppy-mode
//! globals bind in the file scope; strict targets are recorded
//! for the finish-time check in `driver_assign.rs`,
//! `ConstantEvaluator.java:1307-1316`).

use super::collect_visit::CollectVisitor;
use super::core::{Resolver, Use, UseKind};
use super::super_context::SuperPos;
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::after_dot;
use asc_parser::ast::{Expr, ExprKind, SelectorKind, UnOp};
use asc_parser::diag::AscCode;

impl CollectVisitor<'_> {
    /// Assignment targets: sloppy-mode globals bind in the file scope.
    /// Assignment targets: sloppy-mode globals bind in the file scope.
    pub(crate) fn collect_assign_target(&mut self, target: &Expr, value: &Expr, compound: bool) {
        let file = self.file;
        let scope = self.scope;
        // Assigning to an undeclared bare name creates a global instead of
        // failing. Bind it in the file scope so later loads resolve; the
        // store itself is silent in non-strict mode. In strict mode the
        // reference reports the undefined target (`ConstantEvaluator.java:
        // 1307-1316`): record the use and decide at finish, when hoisted
        // declarations are bound.
        if let ExprKind::Ident(name) = &target.kind {
            // Assigning to a `const` binding is a strict error (the store
            // still narrows). The reference points at the assigned value.
            self.resolver
                .check_const_assign(file, scope, name, value.span);
            let global = self.resolver.file_scope_of(scope);
            let resolved = self.resolver.resolve_name_real(scope, name);
            // A store naming a class-scope function binding (a
            // getter/setter/method of the enclosing class) also
            // records: the finish check decides the read-only
            // store (`ConstantEvaluator.java:973-1004`) against
            // the trait tables. Locals shadowing members bind in
            // function scopes and never take this path.
            let class_member_fn = self.resolver.is_class_member_fn(scope, name);
            let target_use = Use {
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
            };
            if !resolved || class_member_fn {
                self.resolver.uses.push(target_use);
            } else {
                // Resolved store: the finish check early-returns
                // on these and deps must not gain an edge, but
                // editor lookup (`symbol_at`) still resolves the
                // name here — record lookup-only.
                self.resolver.lookup_uses.push(target_use);
            }
            if !resolved {
                self.resolver
                    .bind(global, name, BindingKind::Var, target.span);
                self.resolver
                    .implicit_globals
                    .insert((global, name.clone()));
            }
            let inferred = self.resolver.infer_value_type(scope, value);
            self.resolver.narrow_flow(scope, name, inferred);
        } else if matches!(target.kind, ExprKind::Ident(_) | ExprKind::Qualified(_)) {
            self.resolver.note_assign_member(file, scope, target);
            self.collect_expr(target);
        } else if matches!(target.kind, ExprKind::Member { .. }) {
            self.resolver.note_assign_member(file, scope, target);
            // Compound targets also evaluate as loads
            // (`ConstantEvaluator.java:800-820` GET branch over the
            // target ref): slot-null members report the load and
            // the store (`:1006-1016` both sides), while
            // const/read-only/method slots stay store-only (their
            // GET succeeds). Plain `=` records no load. Direct
            // `this.` compounds keep their `MemberAccess` pair via
            // `note_compound_this_member`. A whole-target qualified
            // chain folds to one dotted load in `collect_member_expr`
            // (its early return skips the member load), so compound
            // class-form targets (`Holder.field += …` with the head
            // unbound in this unit) record the final-segment load
            // explicitly through the same receiver classification.
            let compound_chain = compound && self.resolver.qualified_chain(scope, target).is_some();
            let prev = std::mem::replace(&mut self.resolver.super_pos, SuperPos::Store);
            self.collect_member_expr(target, compound && !compound_chain);
            self.resolver.super_pos = prev;
            if compound_chain && let ExprKind::Member { base, selector } = &target.kind {
                self.resolver.note_member_load(file, scope, base, selector);
            }
        } else {
            // `8 >>>= 1`: non-reference target (`kError_AssignmentToNonRefVar`).
            self.resolver.diagnostics.push(Diagnostic {
                path: self.resolver.files[file].clone(),
                message: "Cannot assign to a non-reference value.".to_string(),
                span: target.span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
            self.collect_expr(target);
        }
    }
}

impl Resolver {
    /// `true` when `name`'s innermost binding is a function-kind
    /// binding in a class scope (an accessor/method of the
    /// enclosing class), as opposed to a local/parameter or a
    /// var/const member.
    pub(crate) fn is_class_member_fn(&self, scope: ScopeId, name: &str) -> bool {
        self.binding_scope_of(scope, name)
            .is_some_and(|(bscope, kind)| {
                kind == BindingKind::Function
                    && self.scopes[bscope.0].kind == super::symbols::ScopeKind::Class
            })
    }

    /// Record a `++`/`--` operand for the invalid-increment slot
    /// check (`ConstantEvaluator.java:1453-1500`): member targets
    /// carry their receiver chain like assignment targets; bare
    /// names finish-check against the enclosing class (locals
    /// stay silent). Other operand shapes record nothing.

    /// Record a `++`/`--` operand for the invalid-increment slot
    /// check (`ConstantEvaluator.java:1453-1500`): member targets
    /// carry their receiver chain like assignment targets; bare
    /// names finish-check against the enclosing class (locals
    /// stay silent). Other operand shapes record nothing.
    pub(crate) fn note_increment_operand(
        &mut self,
        file: usize,
        scope: ScopeId,
        operand: &Expr,
        op: UnOp,
    ) {
        let kind = if matches!(op, UnOp::PreInc | UnOp::PostInc) {
            UseKind::IncrementOperand
        } else {
            UseKind::DecrementOperand
        };
        match &operand.kind {
            ExprKind::Member { base, selector } => {
                if let SelectorKind::Name(name) = &selector.kind
                    && let Some(receiver) = self.assign_receiver_static(scope, base)
                {
                    self.uses.push(Use {
                        path: name.clone(),
                        span: after_dot(selector.span),
                        scope,
                        kind,
                        receiver: Some(receiver),
                        file,
                    });
                }
            }
            ExprKind::Ident(name) => {
                self.uses.push(Use {
                    path: name.clone(),
                    span: operand.span,
                    scope,
                    kind,
                    receiver: None,
                    file,
                });
            }
            _ => {}
        }
    }

    /// Record a [`UseKind::AssignMember`] for a plain-name member
    /// assignment target (`recv.prop = …`): the finish-time
    /// read-only check (`ConstantEvaluator.java:973-1004`) decides
    /// from the receiver chain. Qualified selectors and complex
    /// bases record nothing (their slot lookup stays dynamic).

    /// Record a [`UseKind::AssignMember`] for a plain-name member
    /// assignment target (`recv.prop = …`): the finish-time
    /// read-only check (`ConstantEvaluator.java:973-1004`) decides
    /// from the receiver chain. Qualified selectors and complex
    /// bases record nothing (their slot lookup stays dynamic).
    pub(crate) fn note_assign_member(&mut self, file: usize, scope: ScopeId, target: &Expr) {
        if let ExprKind::Member { base, selector } = &target.kind
            && let SelectorKind::Name(name) = &selector.kind
            && let Some(receiver) = self.assign_receiver_static(scope, base)
        {
            self.uses.push(Use {
                path: name.clone(),
                span: after_dot(selector.span),
                scope,
                kind: UseKind::AssignMember,
                receiver: Some(receiver),
                file,
            });
        }
    }
}
