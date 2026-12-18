// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for the closed IR (FLEX-275 S3).
//! Incremental migration: production keeps the GraphTextWriter
//! printer until `ir::tokens` covers every expression and statement
//! kind; tests compare this token printer against the old printer
//! whitespace-normalized.

mod call;
mod expr;
mod ops;
mod stmt;
mod stmt_flow;

pub use expr::{expr_bool_tokens, expr_tokens, supports, try_tokens};
pub use stmt::{block_tokens, body_tokens, needs_semicolon, stmt_semicoloned_tokens, stmt_tokens};

use genco::quote;
use genco_as3::Tokens;

use super::names::PrintCtx;
use super::shape::{self, Prec, WrapSide};
use super::{ExprKind, ExprRef, Lit};

pub(super) fn wrap_if(tokens: Tokens, wrap: bool) -> Tokens {
    if wrap { quote!(($tokens)) } else { tokens }
}

pub(super) fn args_tokens(ctx: &PrintCtx, args: &[ExprRef]) -> Tokens {
    let mut t = Tokens::new();
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            t.append(",");
        }
        t.append(expr::tokens_inner(ctx, arg));
    }
    t
}

pub(super) fn base_tokens(ctx: &PrintCtx, base: &ExprRef) -> Tokens {
    let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    wrap_if(
        expr::tokens_inner(ctx, base),
        shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int,
    )
}
