//! Semantics: static-call receiver chains (`helpers.Util.run(…)`).
//!
//! Split out of `collect_expr` so that file stays under the layout cap;
//! behavior is unchanged.

use super::core::{Resolver, Use, UseKind};
use super::symbols::ScopeId;
use crate::ast::Expr;

impl Resolver {
    /// Record a plain dotted-chain static-call receiver. Returns
    /// `false` when `base` is not such a chain (caller collects it
    /// plainly). The chain folds to one dotted [`UseKind::Load`] over
    /// the whole receiver: diagnosis runs the dotted scope rule
    /// (definition in scope via import/same-package/same-program —
    /// `helpers.Util.run()` with no import is undefined even when the
    /// sibling sits on the source path), and the dependency census
    /// edges the definition only when that same scope test passes
    /// (external receivers keep their edge when cataloged, as in
    /// generated styles bodies). The plain chain carries no
    /// sub-expressions to collect.
    pub(crate) fn note_static_call_receiver(
        &mut self,
        file: usize,
        scope: ScopeId,
        base: &Expr,
    ) -> bool {
        let Some(path) = self.qualified_chain(scope, base) else {
            return false;
        };
        self.uses.push(Use {
            path,
            span: base.span,
            scope,
            kind: UseKind::Load,
            receiver: None,
            file,
        });
        true
    }
}
