// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 dialect hooks (mirror of `as2.rs`): AS3 has no dialect-only
//! IR nodes; it owns the pre-built script declarations.

use genco_as3::{As3, Tokens};

use super::super::{ExprRef, Stmt};
use super::printer::Printer;

impl Printer<'_, As3> {
    /// AS3 has no dialect-only expression kinds.
    #[expect(clippy::unused_self, reason = "dialect hook shared with as2.rs")]
    pub(super) fn dialect_expr(&self, _expr: &ExprRef) -> Tokens {
        Tokens::new()
    }

    /// AS3 has no dialect-only statement kinds.
    #[expect(clippy::unused_self, reason = "dialect hook shared with as2.rs")]
    pub(super) fn dialect_stmt(&self, _stmt: &Stmt) -> Tokens {
        Tokens::new()
    }

    /// Script-level declarations are built as AS3 tokens.
    #[expect(clippy::unused_self, reason = "dialect hook shared with as2.rs")]
    pub(super) fn dialect_decl(&self, tokens: &Tokens) -> Tokens {
        tokens.clone()
    }
}
