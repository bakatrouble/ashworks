// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco token printing for the closed IR.
//!
//! Every printer is a method of [`Printer`] returning the tokens of
//! one dialect (`genco-as3` or `genco-as2`, see [`Syntax`]),
//! composed with `quote!` and the genco item constructors; layout
//! comes from genco. The free functions below are the AS3 entry
//! points used by the exporters; `as2_*` mirror them for AS2.

mod as2;
mod as3;
mod call;
mod coerce;
mod expr;
mod ops;
mod printer;
mod render;
mod stmt;
mod stmt_flow;
mod supports;
mod syntax;

use genco_lang_as2::As2;
use genco_lang_as3::{As3, Tokens};

use super::names::PrintCtx;
use super::{Body, ExprRef, Stmt};

pub(crate) use coerce::{display_convert, needs_coerce, set_value_inner};
pub use printer::Printer;
pub use render::{as2_tokens_to_string, tokens_to_string, tokens_to_string_indented};
pub use stmt::needs_semicolon;
pub use supports::supports;
pub use syntax::{CatchClause, Syntax, Toks};

/// Tokens of an expression (AS3).
#[must_use]
pub fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    Printer::<As3>::new(ctx).expr(expr)
}

/// Java `appendTry` funnel (AS3).
#[must_use]
pub fn try_tokens(
    ctx: &PrintCtx,
    expr: &ExprRef,
    implicit_coerce: &str,
    no_parenthesis: bool,
) -> Tokens {
    Printer::<As3>::new(ctx).try_expr(expr, implicit_coerce, no_parenthesis)
}

/// Java `toStringBoolean` (AS3).
#[must_use]
pub fn expr_bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    Printer::<As3>::new(ctx).bool_expr(expr)
}

/// Print context merged with the body's temp-declaration
/// marks (handle pass output).
fn merged_ctx(ctx: &PrintCtx, body: &Body) -> PrintCtx {
    let mut merged = ctx.clone();
    merged
        .temp_declarations
        .extend(body.temp_declarations.iter().copied());
    merged
}

/// Tokens of a whole converted method body (AS3).
#[must_use]
pub fn body_tokens(ctx: &PrintCtx, body: &Body) -> Tokens {
    let merged = merged_ctx(ctx, body);
    Printer::<As3>::new(&merged).body(body)
}

/// A `{ ... }` block of statements (AS3).
#[must_use]
pub fn block_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    Printer::<As3>::new(ctx).block(stmts)
}

/// One statement with its `;` where needed (AS3).
#[must_use]
pub fn stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    Printer::<As3>::new(ctx).stmt(stmt)
}

/// One statement with its `;` where needed (AS3).
#[must_use]
pub fn stmt_semicoloned_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    stmt_tokens(ctx, stmt)
}

/// Tokens of one AS2 expression (lowering fallback rendering).
pub(crate) fn as2_expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> genco_lang_as2::Tokens {
    Printer::<As2>::new(ctx).expr(expr)
}

/// Tokens of a whole converted AS2 body.
#[must_use]
pub fn as2_body_tokens(ctx: &PrintCtx, body: &Body) -> genco_lang_as2::Tokens {
    let merged = merged_ctx(ctx, body);
    Printer::<As2>::new(&merged).body(body)
}
