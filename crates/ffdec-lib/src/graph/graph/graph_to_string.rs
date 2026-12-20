// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tree printing of `Graph` (split of `Graph.java`):
//! `graphToString` — renders a translated item tree to a
//! writer, skipping a trailing script-end.

use genco::quote;

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_tokens::{ItemTokens, LangTokens, shared_dispatch};
use crate::graph::model::local_data::LocalData;
use crate::graph::model::script_end_item::ScriptEndItem;

impl Graph {
    /// Token-tree form of [`Self::graph_to_string`] (Java
    /// static `graphToString` over a token tree; newlines
    /// are genco push tokens in the tree's dialect).
    #[must_use]
    pub fn graph_to_tokens(
        tree: &[Box<dyn GraphTargetItem>],
        local_data: &LocalData,
    ) -> ItemTokens {
        shared_dispatch(
            local_data.is_as3(),
            || Self::graph_to_tokens_in::<genco_lang_as3::As3>(tree, local_data),
            || Self::graph_to_tokens_in::<genco_lang_as2::As2>(tree, local_data),
        )
    }

    // Dynamic break from the line-state machine (no parent template rows).
    fn graph_to_tokens_in<L: LangTokens>(
        tree: &[Box<dyn GraphTargetItem>],
        local_data: &LocalData,
    ) -> genco::Tokens<L> {
        let mut tree_size = tree.len();
        if tree
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            tree_size -= 1;
        }
        let mut parts: Vec<genco::Tokens<L>> = Vec::new();
        let mut last_new_line = true;
        for (i, ti) in tree.iter().take(tree_size).enumerate() {
            if ti.is_empty() {
                continue;
            }
            let pre_cr: Option<genco::Tokens<L>> =
                if ti.has_single_new_line_around() && !last_new_line {
                    Some(quote!($['\r']))
                } else {
                    None
                };
            let semi = crate::graph::graph_target_item::semicoloned_tokens(ti.as_ref(), local_data)
                .into_lang::<L>();
            let post: Option<genco::Tokens<L>> = if ti.handles_new_line() {
                None
            } else if ti.base().comment.is_empty() {
                Some(quote!($['\r']))
            } else {
                let comment = format!(" //{}", ti.base().comment);
                Some(quote!($comment $['\r']))
            };
            let mut part: genco::Tokens<L> = quote!($pre_cr$semi$post);
            last_new_line = false;
            if ti.has_single_new_line_around() && i + 1 < tree_size {
                part = quote!($part $['\r']);
                last_new_line = true;
            }
            parts.push(part);
        }
        quote!($(for part in &parts => $part))
    }
}
