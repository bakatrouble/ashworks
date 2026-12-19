// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for the closed IR (FLEX-275 S3).
//! Production AVM2 body printing emits tokens here and streams
//! them through genco-as3 defaults (`write_body`). All expression
//! and statement kinds emit into one shared token stream.

mod call;
mod coerce;
mod expr;
mod ops;
mod render;
mod stmt;
mod stmt_flow;

pub use expr::{expr_bool_tokens, expr_tokens, supports, try_tokens};
pub use render::{tokens_to_string, tokens_to_string_indented, write_body, write_tokens};
pub use stmt::{block_tokens, body_tokens, needs_semicolon, stmt_semicoloned_tokens, stmt_tokens};

use genco::tokens::static_literal;
use genco_as3::Tokens;

use super::names::PrintCtx;
use super::shape::{self, Prec, WrapSide};
use super::{ExprKind, ExprRef, Lit};

/// Appends a static literal without allocating.
#[inline]
pub(super) fn sl(out: &mut Tokens, text: &'static str) {
    out.append(static_literal(text));
}

pub(super) fn emit_args(ctx: &PrintCtx, args: &[ExprRef], out: &mut Tokens) {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            sl(out, ",");
        }
        expr::emit_expr(ctx, arg, out);
    }
}

pub(super) fn emit_base(ctx: &PrintCtx, base: &ExprRef, out: &mut Tokens) {
    let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    let wrap = shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int;
    if wrap {
        sl(out, "(");
    }
    expr::emit_expr(ctx, base, out);
    if wrap {
        sl(out, ")");
    }
}
