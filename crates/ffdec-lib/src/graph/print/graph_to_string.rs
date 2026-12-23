// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tree printing of `Graph` (split of `Graph.java`):
//! `graphToString` — renders a translated item tree to
//! text, skipping a trailing script-end.

use ash_ast::as2::ast::{Statement as As2Statement, StatementKind as As2StatementKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::graph_target_item::semicoloned_tokens;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::{ItemTokens, shared_is_as3};
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::script_end_item::ScriptEndItem;

#[must_use]
pub fn graph_to_tokens(tree: &[ItemId], shared: &SharedContext, state: &RenderState) -> ItemTokens {
    let mut tree_size = tree.len();
    if tree.last().is_some_and(|last| {
        with_item(*last, |item| item.as_item::<ScriptEndItem>().is_some()).unwrap_or_default()
    }) {
        tree_size -= 1;
    }
    // Blank-line placement (`single_new_line`) has no
    // structured form; statement lists render items on
    // consecutive lines (whitespace-only difference).
    let as3 = shared_is_as3(None, shared, state);
    let mut stmts_as3: Vec<As3Stmt> = Vec::new();
    let mut stmts_as2: Vec<As2Statement> = Vec::new();
    for ti in tree.iter().take(tree_size) {
        let view = with_item(*ti, |item| {
            (
                item.is_empty(),
                item.handles_new_line(),
                item.base().comment.clone(),
            )
        });
        let Some((is_empty, handles_new_line, comment)) = view else {
            continue;
        };
        if is_empty {
            continue;
        }
        if as3 {
            stmts_as3.push(semicoloned_tokens(*ti, shared, state).stmt_as3());
        } else {
            stmts_as2.push(semicoloned_tokens(*ti, shared, state).stmt_as2());
        }
        if !handles_new_line && !comment.is_empty() {
            let payload = format!("//{comment}");
            if as3 {
                stmts_as3.push(As3Stmt::new(As3StmtKind::Comment(payload)));
            } else {
                stmts_as2.push(As2Spanned::new(
                    As2Span::default(),
                    As2StatementKind::Comment(payload),
                ));
            }
        }
    }
    if as3 {
        ItemTokens::as3_stmts(stmts_as3)
    } else {
        ItemTokens::as2_stmts(stmts_as2)
    }
}
