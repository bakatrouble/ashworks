//! Semantics: collection: assignment targets (sloppy-mode
//! globals bind in the file scope; strict targets are recorded
//! for the finish-time check in `driver_assign.rs`,
//! `ConstantEvaluator.java:1307-1316`).

use super::core::{Receiver, Resolver, Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::after_dot;
use crate::ast::{Expr, ExprKind, SelectorKind};
use crate::diag::AscCode;

impl Resolver {
    /// Assignment targets: sloppy-mode globals bind in the file scope.
    pub(crate) fn collect_assign_target(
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
            let resolved = self.resolve_name_real(scope, name);
            // A store naming a class-scope function binding (a
            // getter/setter/method of the enclosing class) also
            // records: the finish check decides the read-only
            // store (`ConstantEvaluator.java:973-1004`) against
            // the trait tables. Locals shadowing members bind in
            // function scopes and never take this path.
            let class_member_fn = self.is_class_member_fn(scope, name);
            if !resolved || class_member_fn {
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
            }
            if !resolved {
                self.bind(global, name, BindingKind::Var, target.span);
                self.implicit_globals.insert((global, name.clone()));
            }
            let inferred = self.infer_value_type(scope, value);
            self.narrow_flow(scope, name, inferred);
        } else if matches!(
            target.kind,
            ExprKind::Ident(_) | ExprKind::Member { .. } | ExprKind::Qualified(_)
        ) {
            self.note_assign_member(file, scope, target);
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

    /// Receiver chain for an assignment base: like
    /// [`Resolver::receiver_static`], plus plain member segments
    /// (`a.b.c = …` keeps `a.b` so the check can type the final
    /// segment from `b`'s declared value type) and cast segments
    /// (`(x as T).ro = …`, `T(x).ro = …`, `(x).ro = …` type the
    /// receiver as the cast target type, `ConstantEvaluator`
    /// slot lookup on the coerced receiver `:927-973`).
    pub(crate) fn assign_receiver_static(&self, scope: ScopeId, base: &Expr) -> Option<Receiver> {
        match &base.kind {
            ExprKind::Member {
                base: inner,
                selector,
            } => {
                let SelectorKind::Name(name) = &selector.kind else {
                    return None;
                };
                Some(Receiver::Member {
                    scope,
                    base: Box::new(self.assign_receiver_static(scope, inner)?),
                    name: name.clone(),
                })
            }
            ExprKind::As { ty, .. } => Some(Receiver::Class(ty.base.replace("::", "."))),
            ExprKind::Paren(exprs) if exprs.len() == 1 => {
                self.assign_receiver_static(scope, &exprs[0])
            }
            ExprKind::Call { callee, args } if args.len() == 1 => {
                self.call_cast_receiver(scope, callee)
            }
            _ => self.receiver_static(scope, base),
        }
    }

    /// Class-call cast receiver (`T(x)` / `pkg.T(x)`): the callee
    /// must name a class in scope (a class/interface binding or an
    /// import), or a dotted package chain whose head is unbound
    /// or class-like. Function/method callees record nothing —
    /// their result types stay unknown to this check, and an
    /// unimported short class name stays silent here (the
    /// reference reports it as an undefined method instead).
    fn call_cast_receiver(&self, scope: ScopeId, callee: &Expr) -> Option<Receiver> {
        match &callee.kind {
            ExprKind::Ident(name) => {
                let (_, kind) = self.binding_scope_of(scope, name)?;
                matches!(
                    kind,
                    BindingKind::Class | BindingKind::Interface | BindingKind::Import { .. }
                )
                .then(|| Receiver::Class(name.clone()))
            }
            ExprKind::Member { .. } => {
                let mut parts: Vec<String> = Vec::new();
                let mut current = callee;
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
                            parts.push(head.clone());
                            break;
                        }
                        _ => return None,
                    }
                }
                let head = parts.last()?;
                if let Some((_, kind)) = self.binding_scope_of(scope, head)
                    && !matches!(
                        kind,
                        BindingKind::Class | BindingKind::Interface | BindingKind::Import { .. }
                    )
                {
                    return None;
                }
                parts.reverse();
                Some(Receiver::Class(parts.join(".")))
            }
            _ => None,
        }
    }
}
