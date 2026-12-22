// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tree printing of `Graph` (split of `Graph.java`):
//! `graphToString` — renders a translated item tree to
//! text, skipping a trailing script-end.

use std::fmt::Write as _;

use crate::graph::graph::GraphContext;
use crate::graph::graph_target_item::semicoloned_tokens;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::{ItemTokens, shared_is_as3};
use crate::graph::model::local_data::LocalData;
use crate::graph::model::script_end_item::ScriptEndItem;

impl GraphContext {
    /// Text form of `graphToString` (Java static
    /// `graphToString`): items joined with the
    /// line-state machine's newline pushes.
    #[must_use]
    pub fn graph_to_tokens(tree: &[ItemId], local_data: &LocalData) -> ItemTokens {
        let mut tree_size = tree.len();
        if tree.last().is_some_and(|last| {
            with_item(*last, |item| {
                item.as_any().downcast_ref::<ScriptEndItem>().is_some()
            })
            .unwrap_or_default()
        }) {
            tree_size -= 1;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut last_new_line = true;
        for (i, ti) in tree.iter().take(tree_size).enumerate() {
            let view = with_item(*ti, |item| {
                (
                    item.is_empty(),
                    item.has_single_new_line_around(),
                    item.handles_new_line(),
                    item.base().comment.clone(),
                )
            });
            let Some((is_empty, single_new_line, handles_new_line, comment)) = view else {
                continue;
            };
            if is_empty {
                continue;
            }
            let mut part = String::new();
            if single_new_line && !last_new_line {
                part.push('\n');
            }
            let semi = semicoloned_tokens(*ti, local_data).into_as3();
            part.push_str(&semi);
            if !handles_new_line {
                if comment.is_empty() {
                    part.push('\n');
                } else {
                    let _ = write!(part, " //{comment}");
                    part.push('\n');
                }
            }
            last_new_line = false;
            if single_new_line && i + 1 < tree_size {
                part.push('\n');
                last_new_line = true;
            }
            parts.push(part);
        }
        ItemTokens::shared(parts.concat(), shared_is_as3(None, local_data))
    }
}
