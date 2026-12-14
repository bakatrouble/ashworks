//! Semantics: static-call receiver chains (`helpers.Util.run(…)`).
//!
//! Split out of `collect_expr` so that file stays under the layout cap;
//! behavior is unchanged.

use super::core::{Resolver, Use, UseKind, is_external_head};
use super::symbols::ScopeId;
use crate::ast::{Expr, ExprKind};

impl Resolver {
    /// Record a plain dotted-chain static-call receiver. Returns
    /// `false` when `base` is not such a chain (caller collects it
    /// plainly). Unlike a value load, the reference records no edge
    /// for a local-package receiver (the sibling stays unlinked),
    /// while an external-package receiver
    /// (`mx.utils.ObjectUtil.compare(…)` in generated styles bodies)
    /// keeps its expression edge. The plain chain carries no
    /// sub-expressions to collect; the head load still records for
    /// diagnostics.
    pub(crate) fn note_static_call_receiver(
        &mut self,
        file: usize,
        scope: ScopeId,
        base: &Expr,
    ) -> bool {
        let Some(path) = self.qualified_chain(scope, base) else {
            return false;
        };
        let head = path.split('.').next().unwrap_or(&path);
        if is_external_head(head) {
            self.uses.push(Use {
                path,
                span: base.span,
                scope,
                kind: UseKind::QualifiedLoad,
                receiver: None,
                file,
            });
        }
        let mut current = base;
        while let ExprKind::Member { base: inner, .. } = &current.kind {
            current = inner;
        }
        if let ExprKind::Ident(name) = &current.kind {
            self.note_member_base(file, current.span);
            self.uses.push(Use {
                path: name.clone(),
                span: current.span,
                scope,
                kind: UseKind::Load,
                receiver: None,
                file,
            });
        }
        true
    }
}
