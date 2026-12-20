// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tree printing of `Graph` (split of `Graph.java`):
//! `graphToString` — renders a translated item tree to a
//! writer, skipping a trailing script-end.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::helpers::to_string_semicoloned;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::script_end_item::ScriptEndItem;

impl Graph {
    /// Renders a tree to text (Java static `graphToString`).
    pub fn graph_to_string<'a>(
        tree: &[Box<dyn GraphTargetItem>],
        writer: &'a mut GraphTextWriter,
        local_data: &LocalData,
    ) -> &'a mut GraphTextWriter {
        let mut last_new_line = true;
        let mut tree_size = tree.len();
        if tree
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            tree_size -= 1;
        }
        for (i, ti) in tree.iter().take(tree_size).enumerate() {
            if !ti.is_empty() {
                if ti.has_single_new_line_around() && !last_new_line {
                    writer.new_line();
                }
                to_string_semicoloned(ti.as_ref(), writer, local_data);
                if !ti.handles_new_line() {
                    if !ti.base().comment.is_empty() {
                        writer.append(" //");
                        writer.append(&ti.base().comment.clone());
                    }
                    writer.new_line();
                }
                last_new_line = false;
                if ti.has_single_new_line_around() && i + 1 < tree_size {
                    writer.new_line();
                    last_new_line = true;
                }
            }
        }
        writer
    }

    /// Token-tree form of [`Self::graph_to_string`] (Java
    /// static `graphToString` over a token tree; newlines
    /// are genco push tokens in the tree's dialect).
    #[must_use]
    pub fn graph_to_tokens(
        tree: &[Box<dyn GraphTargetItem>],
        local_data: &LocalData,
    ) -> ItemTokens {
        let mut tree_size = tree.len();
        if tree
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            tree_size -= 1;
        }
        let mut acc = ItemTokens::empty(local_data.is_as3());
        let mut last_new_line = true;
        for (i, ti) in tree.iter().take(tree_size).enumerate() {
            if !ti.is_empty() {
                if ti.has_single_new_line_around() && !last_new_line {
                    acc.push();
                }
                acc = acc.concat(crate::graph::graph_target_item::semicoloned_tokens(
                    ti.as_ref(),
                    local_data,
                ));
                if !ti.handles_new_line() {
                    if !ti.base().comment.is_empty() {
                        let comment = format!(" //{}", ti.base().comment);
                        acc.push_literal(&comment);
                    }
                    acc.push();
                }
                last_new_line = false;
                if ti.has_single_new_line_around() && i + 1 < tree_size {
                    acc.push();
                    last_new_line = true;
                }
            }
        }
        acc
    }
}
