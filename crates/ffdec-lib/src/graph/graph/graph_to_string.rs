// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tree printing of `Graph` (split of `Graph.java`):
//! `graphToString` — renders a translated item tree to
//! text, skipping a trailing script-end.

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_tokens::{ItemTokens, shared_is_as3};
use crate::graph::model::local_data::LocalData;
use crate::graph::model::script_end_item::ScriptEndItem;

impl Graph {
    /// Text form of `graphToString` (Java static
    /// `graphToString`): items joined with the
    /// line-state machine's newline pushes.
    #[must_use]
    pub fn graph_to_tokens(
        tree: &[Box<dyn GraphTargetItem>],
        local_data: &LocalData,
    ) -> ItemTokens {
        use std::fmt::Write as _;
        let mut tree_size = tree.len();
        if tree
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            tree_size -= 1;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut last_new_line = true;
        for (i, ti) in tree.iter().take(tree_size).enumerate() {
            if ti.is_empty() {
                continue;
            }
            let mut part = String::new();
            if ti.has_single_new_line_around() && !last_new_line {
                part.push('\n');
            }
            let semi = crate::graph::graph_target_item::semicoloned_tokens(ti.as_ref(), local_data)
                .into_as3();
            part.push_str(&semi);
            if !ti.handles_new_line() {
                if ti.base().comment.is_empty() {
                    part.push('\n');
                } else {
                    let _ = write!(part, " //{}", ti.base().comment);
                    part.push('\n');
                }
            }
            last_new_line = false;
            if ti.has_single_new_line_around() && i + 1 < tree_size {
                part.push('\n');
                last_new_line = true;
            }
            parts.push(part);
        }
        ItemTokens::shared(parts.concat(), shared_is_as3(None, local_data))
    }
}
