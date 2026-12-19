//! Semantics: cast type-operand collection (`as`/`is`/`instanceof`).

use super::core::{Resolver, Use, UseKind};
use super::symbols::ScopeId;
use asc_parser::ast::TypeExpression;

impl Resolver {
    /// Direct cast type operand: the head records the cast kind
    /// (empty args) or a plain `Type` use (apply heads); type
    /// arguments containing `::` record nothing — the reference
    /// accepts `as Vector.<CONFIG::N>` defined or not.
    pub(crate) fn collect_cast_type(
        &mut self,
        file: usize,
        scope: ScopeId,
        ty: &TypeExpression,
        kind: UseKind,
    ) {
        if !ty.is_star() && ty.base != "void" && (ty.args.is_empty() || !ty.base.contains("::")) {
            self.uses.push(Use {
                path: ty.base.clone(),
                span: ty.span,
                scope,
                kind: if ty.args.is_empty() {
                    kind
                } else {
                    UseKind::Type
                },
                receiver: None,
                node: None,
                file,
            });
        }
        for a in &ty.args {
            self.collect_cast_arg(file, scope, a);
        }
    }

    fn collect_cast_arg(&mut self, file: usize, scope: ScopeId, ty: &TypeExpression) {
        if !ty.base.contains("::") && !ty.is_star() && ty.base != "void" {
            self.uses.push(Use {
                path: ty.base.clone(),
                span: ty.span,
                scope,
                kind: UseKind::Type,
                receiver: None,
                node: None,
                file,
            });
        }
        for a in &ty.args {
            self.collect_cast_arg(file, scope, a);
        }
    }
}
