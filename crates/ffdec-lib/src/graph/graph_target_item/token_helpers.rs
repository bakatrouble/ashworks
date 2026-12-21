// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plain-text counterparts of the `GraphTargetItem`
//! printing helpers: semicoloned item text and command
//! blocks (Java `toStringSemicoloned` / `appendCommands`
//! / `appendBlock`).

use crate::graph::item_tokens::{ItemTokens, braced_text, shared_is_as3};
use crate::graph::model::local_data::LocalData;

use super::GraphTargetItem;

/// Item text plus `;` when the item needs one (Java
/// `GraphTargetItem.toStringSemicoloned`).
#[must_use]
pub fn semicoloned_tokens(item: &dyn GraphTargetItem, local_data: &LocalData) -> ItemTokens {
    let tokens = item.tokens(local_data);
    if !item.needs_semicolon() {
        return tokens;
    }
    match tokens {
        ItemTokens::As3(text) => ItemTokens::As3(format!("{text};")),
        ItemTokens::As2(text) => ItemTokens::As2(format!("{text};")),
    }
}

/// Command list text (Java `GraphTargetItem.appendCommands`,
/// line-info placement disabled in Java — `useLineInfo =
/// false` — ported as written), optionally wrapped in a
/// block (Java `appendBlock` when `as_block`).
#[must_use]
pub fn commands_tokens(
    local_data: &LocalData,
    commands: &[&dyn GraphTargetItem],
    as_block: bool,
) -> ItemTokens {
    let mut lines: Vec<String> = Vec::new();
    let mut prev_comment = String::new();
    for ti in commands {
        if ti.is_empty() {
            continue;
        }
        let tokens = semicoloned_tokens(*ti, local_data).into_as3();
        let comment = ti.base().comment.clone();
        let line = if lines.is_empty() {
            tokens
        } else if prev_comment.is_empty() {
            format!("\n{tokens}")
        } else {
            format!(" //{prev_comment}\n{tokens}")
        };
        lines.push(line);
        prev_comment = comment;
    }
    let joined: String = lines.concat();
    let tail = if prev_comment.is_empty() {
        String::new()
    } else {
        format!(" //{prev_comment}")
    };
    let text = if as_block {
        braced_text(&format!("{joined}{tail}"))
    } else {
        format!("{joined}{tail}")
    };
    ItemTokens::shared(text, shared_is_as3(None, local_data))
}

/// Command block text (Java `GraphTargetItem.appendBlock`).
#[must_use]
pub fn block_tokens(
    local_data: &LocalData,
    commands: &[&dyn GraphTargetItem],
    prev_line_item: Option<&dyn GraphTargetItem>,
) -> ItemTokens {
    let _ = prev_line_item;
    commands_tokens(local_data, commands, true)
}

/// `block_tokens` over arena ids (current unit arena).
#[must_use]
pub fn block_tokens_ids(
    local_data: &LocalData,
    commands: &[crate::graph::item_arena::ItemId],
    prev_line_item: Option<&dyn GraphTargetItem>,
) -> ItemTokens {
    let Some(arena) = crate::graph::item_arena::current_arena() else {
        return ItemTokens::empty(true);
    };
    let arena = arena.borrow();
    let refs: Vec<&dyn GraphTargetItem> = commands.iter().map(|id| arena.get(*id)).collect();
    block_tokens(local_data, &refs, prev_line_item)
}
