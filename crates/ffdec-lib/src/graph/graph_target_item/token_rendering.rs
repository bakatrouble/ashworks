// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plain-text counterparts of the `GraphTargetItem`
//! printing helpers: semicoloned item text and command
//! blocks (Java `toStringSemicoloned` / `appendCommands`
//! / `appendBlock`).

use ash_ast::as2::ast::{Statement as As2Statement, StatementKind as As2StatementKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::{ItemTokens, shared_is_as3};
use crate::graph::model::local_data::{RenderState, SharedContext};

/// Item text plus `;` when the item needs one (Java
/// `GraphTargetItem.toStringSemicoloned`).
#[must_use]
pub fn semicoloned_tokens(item: ItemId, shared: &SharedContext, state: &RenderState) -> ItemTokens {
    let (mut tokens, needs_semicolon) = must_with_item(item, |item| {
        (item.tokens(shared, state), item.needs_semicolon())
    });
    if !needs_semicolon {
        return tokens;
    }
    tokens.append_suffix(";");
    tokens
}

/// Command list statements (Java `GraphTargetItem.appendCommands`,
/// line-info placement disabled in Java — `useLineInfo =
/// false` — ported as written), optionally wrapped in a
/// block (Java `appendBlock` when `as_block`). Item
/// comments become comment statements before the next item
/// (trailing comment last), as the text form placed them.
#[must_use]
pub fn commands_tokens(
    shared: &SharedContext,
    state: &RenderState,
    commands: &[ItemId],
    as_block: bool,
) -> ItemTokens {
    let as3 = shared_is_as3(None, shared, state);
    let mut stmts_as3: Vec<As3Stmt> = Vec::new();
    let mut stmts_as2: Vec<As2Statement> = Vec::new();
    let mut prev_comment = String::new();
    let mut any = false;
    for ti in commands {
        let view = with_item(*ti, |item| (item.is_empty(), item.base().comment.clone()));
        let Some((is_empty, comment)) = view else {
            continue;
        };
        if is_empty {
            continue;
        }
        if any && !prev_comment.is_empty() {
            let payload = format!("//{prev_comment}");
            if as3 {
                stmts_as3.push(As3Stmt::new(As3StmtKind::Comment(payload)));
            } else {
                stmts_as2.push(As2Spanned::new(
                    As2Span::default(),
                    As2StatementKind::Comment(payload),
                ));
            }
        }
        if as3 {
            stmts_as3.push(semicoloned_tokens(*ti, shared, state).stmt_as3());
        } else {
            stmts_as2.push(semicoloned_tokens(*ti, shared, state).stmt_as2());
        }
        any = true;
        prev_comment = comment;
    }
    if any && !prev_comment.is_empty() {
        let payload = format!("//{prev_comment}");
        if as3 {
            stmts_as3.push(As3Stmt::new(As3StmtKind::Comment(payload)));
        } else {
            stmts_as2.push(As2Spanned::new(
                As2Span::default(),
                As2StatementKind::Comment(payload),
            ));
        }
    }
    if as3 {
        if as_block {
            ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Block(stmts_as3)))
        } else {
            ItemTokens::as3_stmts(stmts_as3)
        }
    } else if as_block {
        ItemTokens::as2_stmt(As2Spanned::block(stmts_as2))
    } else {
        ItemTokens::as2_stmts(stmts_as2)
    }
}

/// Command block text (Java `GraphTargetItem.appendBlock`).
#[must_use]
pub fn block_tokens(
    shared: &SharedContext,
    state: &RenderState,
    commands: &[ItemId],
    prev_line_item: Option<ItemId>,
) -> ItemTokens {
    let _ = prev_line_item;
    commands_tokens(shared, state, commands, true)
}

/// `block_tokens` over arena ids (current unit arena).
#[must_use]
pub fn block_tokens_ids(
    shared: &SharedContext,
    state: &RenderState,
    commands: &[ItemId],
    prev_line_item: Option<ItemId>,
) -> ItemTokens {
    block_tokens(shared, state, commands, prev_line_item)
}
