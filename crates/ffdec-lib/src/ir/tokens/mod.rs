// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plain-text printing for the closed IR (AS3 forms).
//!
//! Every printer returns rendered source text built
//! with `format!` (replacing the former genco token
//! printer with identical output). The free functions
//! below are the AS3 entry points used by the
//! exporters and by `ir::lower` raw-text fallbacks.

mod assign;
mod call;
mod coerce;
mod expr;
mod ops;
mod printer;
mod stmt;
mod stmt_flow;
mod supports;

use super::names::PrintCtx;
use super::{Body, ExprRef, Stmt};

pub(crate) use coerce::{display_convert, needs_coerce, set_value_inner};
pub use printer::{CatchClause, Printer};
pub use stmt::needs_semicolon;
pub use supports::supports;

/// Text of an expression (AS3).
#[must_use]
pub fn expr_text(ctx: &PrintCtx, expr: &ExprRef) -> String {
    Printer::new(ctx).expr(expr)
}

/// Java `appendTry` funnel (AS3).
#[must_use]
pub fn try_text(
    ctx: &PrintCtx,
    expr: &ExprRef,
    implicit_coerce: &str,
    no_parenthesis: bool,
) -> String {
    Printer::new(ctx).try_expr(expr, implicit_coerce, no_parenthesis)
}

/// Java `toStringBoolean` (AS3).
#[must_use]
pub fn bool_text(ctx: &PrintCtx, expr: &ExprRef) -> String {
    Printer::new(ctx).bool_expr(expr)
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

/// Text of a whole converted method body (AS3).
#[must_use]
pub fn body_text(ctx: &PrintCtx, body: &Body) -> String {
    let merged = merged_ctx(ctx, body);
    Printer::new(&merged).body(body)
}

/// A `{ ... }` block of statements (AS3).
#[must_use]
pub fn block_text(ctx: &PrintCtx, stmts: &[Stmt]) -> String {
    Printer::new(ctx).block(stmts)
}

/// One statement with its `;` where needed (AS3).
#[must_use]
pub fn stmt_text(ctx: &PrintCtx, stmt: &Stmt) -> String {
    Printer::new(ctx).stmt(stmt)
}
