// SPDX-License-Identifier: LGPL-3.0-or-later
//! Token-tree counterparts of the `GraphTargetItem`
//! printing helpers: semicoloned item text and command
//! blocks (Java `toStringSemicoloned` / `appendCommands`
//! / `appendBlock`). Layout (newlines, indentation) comes
//! from generic `quote!` templates over the dialect.

use genco::quote;

use crate::graph::item_tokens::{ItemTokens, LangTokens, shared_dispatch};
use crate::graph::model::local_data::LocalData;

use super::GraphTargetItem;

/// Item tokens plus `;` when the item needs one (Java
/// `GraphTargetItem.toStringSemicoloned`).
#[must_use]
pub fn semicoloned_tokens(item: &dyn GraphTargetItem, local_data: &LocalData) -> ItemTokens {
    let tokens = item.tokens(local_data);
    if !item.needs_semicolon() {
        return tokens;
    }
    match tokens {
        ItemTokens::As3(tokens) => ItemTokens::As3(quote!($tokens;)),
        ItemTokens::As2(tokens) => ItemTokens::As2(quote!($tokens;)),
    }
}

/// Command list tokens in one dialect (see
/// [`commands_tokens`]).
fn commands_tokens_in<L: LangTokens>(
    local_data: &LocalData,
    commands: &[Box<dyn GraphTargetItem>],
    as_block: bool,
) -> genco::Tokens<L> {
    let mut lines: Vec<genco::Tokens<L>> = Vec::new();
    let mut prev_comment = String::new();
    for ti in commands {
        if ti.is_empty() {
            continue;
        }
        let tokens = semicoloned_tokens(ti.as_ref(), local_data).into_lang::<L>();
        let comment = ti.base().comment.clone();
        // Dynamic break from the line-state machine (no parent template rows).
        let line: genco::Tokens<L> = if lines.is_empty() {
            tokens
        } else if prev_comment.is_empty() {
            quote!($['\r'] $tokens)
        } else {
            let tail = format!(" //{prev_comment}");
            quote!($tail $['\r'] $tokens)
        };
        lines.push(line);
        prev_comment = comment;
    }
    let tail_toks: Option<genco::Tokens<L>> = if prev_comment.is_empty() {
        None
    } else {
        let tail = format!(" //{prev_comment}");
        Some(quote!($tail))
    };
    if as_block {
        quote! {
            {
                $(ref toks { toks.indent(); })
                $(for line in &lines => $line)
                $tail_toks
                $(ref toks { toks.unindent(); })
            }
        }
    } else {
        quote!($(for line in &lines => $line) $tail_toks)
    }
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
    shared_dispatch(
        local_data.is_as3(),
        || commands_tokens_in::<genco_lang_as3::As3>(local_data, commands, as_block),
        || commands_tokens_in::<genco_lang_as2::As2>(local_data, commands, as_block),
    )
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
