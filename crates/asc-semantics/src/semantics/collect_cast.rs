//! Semantics: cast type-operand collection (`as`/`is`/`instanceof`).

use super::core::{Resolver, Use, UseKind};
use super::symbols::ScopeId;
use ash_asc_parser::ast::TypeRef;

impl Resolver {
    /// Direct cast type operand: the head records the cast kind
    /// (empty args) or a plain `Type` use (apply heads); type
    /// arguments containing `::` record nothing — the reference
    /// accepts `as Vector.<CONFIG::N>` defined or not.
    pub(crate) fn collect_cast_type(
        &mut self,
        file: usize,
        scope: ScopeId,
        ty: &TypeRef,
        kind: UseKind,
    ) {
        if !ty.is_star() && !ty.is_void() && (ty.args().is_empty() || !ty.has_qualified()) {
            self.uses.push(Use {
                path: ty.head(),
                span: ty.span,
                scope,
                kind: if ty.args().is_empty() {
                    kind
                } else {
                    UseKind::Type
                },
                receiver: None,
                node: None,
                file,
            });
        }
        for a in ty.args() {
            self.collect_cast_arg(file, scope, a);
        }
    }

    fn collect_cast_arg(&mut self, file: usize, scope: ScopeId, ty: &TypeRef) {
        if !ty.has_qualified() && !ty.is_star() && !ty.is_void() {
            self.uses.push(Use {
                path: ty.head(),
                span: ty.span,
                scope,
                kind: UseKind::Type,
                receiver: None,
                node: None,
                file,
            });
        }
        for a in ty.args() {
            self.collect_cast_arg(file, scope, a);
        }
    }
}
