// SPDX-License-Identifier: LGPL-3.0-or-later
//! Token-tree counterparts of the `GraphTargetItem`
//! printing helpers: semicoloned item text and command
//! blocks (Java `toStringSemicoloned` / `appendCommands`
//! / `appendBlock`). Layout (newlines, indentation) is
//! genco push/indent tokens in the tree's dialect.

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;

use super::GraphTargetItem;

/// Item tokens plus `;` when the item needs one (Java
/// `GraphTargetItem.toStringSemicoloned`).
#[must_use]
pub fn semicoloned_tokens(item: &dyn GraphTargetItem, local_data: &LocalData) -> ItemTokens {
    let mut tokens = item.tokens(local_data);
    if item.needs_semicolon() {
        tokens.push_literal(";");
    }
    tokens
}

/// Command list tokens (Java `GraphTargetItem.appendCommands`,
/// line-info placement disabled in Java — `useLineInfo =
/// false` — ported as written), optionally wrapped in a
/// block (Java `appendBlock` when `as_block`).
#[must_use]
pub fn commands_tokens(
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
    as_block: bool,
) -> ItemTokens {
    let mut rendered: Vec<ItemTokens> = Vec::new();
    let mut comments: Vec<String> = Vec::new();
    for ti in commands {
        if !ti.is_empty() {
            rendered.push(semicoloned_tokens(ti.as_ref(), local_data));
            comments.push(ti.base().comment.clone());
        }
    }
    let mut acc = ItemTokens::empty(!matches!(rendered.first(), Some(ItemTokens::As2(_))));
    if as_block {
        acc.push_literal("{");
        acc.indent();
        acc.push();
    }
    let count = rendered.len();
    let mut prev_comment = String::new();
    for (index, (tokens, comment)) in rendered.into_iter().zip(comments).enumerate() {
        if index > 0 {
            if !prev_comment.is_empty() {
                let tail = format!(" //{prev_comment}");
                acc.push_literal(&tail);
            }
            acc.push();
        } else if !prev_comment.is_empty() {
            let head = format!(" /*{prev_comment} */ ");
            acc.push_literal(&head);
        }
        acc = acc.concat(tokens);
        prev_comment = comment;
    }
    if !prev_comment.is_empty() {
        let tail = format!(" //{prev_comment}");
        acc.push_literal(&tail);
    }
    if as_block {
        if count > 0 {
            acc.push();
        }
        acc.unindent();
        acc.push();
        acc.push_literal("}");
    }
    acc
}

/// Command block tokens (Java `GraphTargetItem.appendBlock`).
#[must_use]
pub fn block_tokens(
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
    prev_line_item: Option<&dyn GraphTargetItem>,
) -> ItemTokens {
    let _ = prev_line_item;
    commands_tokens(local_data, commands, true)
}
