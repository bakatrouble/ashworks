// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for the closed IR (FLEX-275 S3).
//! Production AVM2 body printing emits tokens here and streams
//! them through genco-as3 defaults (`write_body`). Every printer
//! is a pure function `IR node -> Tokens` composed with `quote!`
//! and the genco-as3 items; layout comes from genco.

mod call;
mod coerce;
mod expr;
mod ops;
mod render;
mod stmt;
mod stmt_flow;
mod supports;

use genco_as3::{GroupItem, Tokens};

pub use expr::{expr_bool_tokens, expr_tokens, supports, try_tokens};
pub use render::{tokens_to_string, tokens_to_string_indented, write_body, write_tokens};
pub use stmt::{block_tokens, body_tokens, needs_semicolon, stmt_semicoloned_tokens, stmt_tokens};

/// `inner` in parentheses when `wrap`, else unchanged.
fn group_if(wrap: bool, inner: Tokens) -> Tokens {
    if wrap {
        GroupItem::tokens(&inner)
    } else {
        inner
    }
}
