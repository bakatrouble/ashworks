// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plain-text counterparts of the `GraphTargetItem`
//! printing helpers: semicoloned item text and command
//! blocks (Java `toStringSemicoloned` / `appendCommands`
//! / `appendBlock`).

use crate::graph::item_tokens::{ItemTokens, braced_text, shared_is_as3};
use crate::graph::model::local_data::LocalData;

/// Item text plus `;` when the item needs one (Java
/// `GraphTargetItem.toStringSemicoloned`).
#[must_use]
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub fn semicoloned_tokens(
    item: crate::graph::item_arena::ItemId,
    local_data: &LocalData,
) -> ItemTokens {
    let (tokens, needs_semicolon) = crate::graph::item_arena::with_item(item, |item| {
        (item.tokens(local_data), item.needs_semicolon())
    })
    .expect("unit arena installed");
    if !needs_semicolon {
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
    commands: &[crate::graph::item_arena::ItemId],
    as_block: bool,
) -> ItemTokens {
    let mut lines: Vec<String> = Vec::new();
    let mut prev_comment = String::new();
    for ti in commands {
        let view = crate::graph::item_arena::with_item(*ti, |item| {
            (
                item.is_empty(),
                semicoloned_tokens(*ti, local_data).into_as3(),
                item.base().comment.clone(),
            )
        });
        let Some((is_empty, tokens, comment)) = view else {
            continue;
        };
        if is_empty {
            continue;
        }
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
    commands: &[crate::graph::item_arena::ItemId],
    prev_line_item: Option<crate::graph::item_arena::ItemId>,
) -> ItemTokens {
    let _ = prev_line_item;
    commands_tokens(local_data, commands, true)
}

/// `block_tokens` over arena ids (current unit arena).
#[must_use]
pub fn block_tokens_ids(
    local_data: &LocalData,
    commands: &[crate::graph::item_arena::ItemId],
    prev_line_item: Option<crate::graph::item_arena::ItemId>,
) -> ItemTokens {
    block_tokens(local_data, commands, prev_line_item)
}
