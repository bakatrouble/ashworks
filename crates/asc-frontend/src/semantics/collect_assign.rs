//! Semantics: collection: assignment targets (sloppy-mode
//! globals bind in the file scope; strict targets are recorded
//! for the finish-time check in `driver_assign.rs`,
//! `ConstantEvaluator.java:1307-1316`).

use super::core::{Resolver, Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use crate::ast::{Expr, ExprKind};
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
}
