// SPDX-License-Identifier: LGPL-3.0-or-later
//! Final processing of `Graph` (split of `Graph.java`):
//! `finalProcessStack` (base no-op hook), `finalProcessAll`,
//! `finalProcess` (constant-branch flattening and line-based
//! for-loop recognition) and `finalProcessAfter` (exit/pop
//! handling, redundant labeled-break elimination, trailing
//! continue removal).
//!
//! Java mutates live lists; here lists are owned
//! `Vec<Box<dyn GraphTargetItem>>` and items are taken out /
//! cloned at construction sites (crate-wide idiom). Line-based
//! recognition uses `get_line()` (source line, 0 when absent).

use std::collections::HashSet;

use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::{LoopItem, as_loop_item};
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Final stack processing (Java `finalProcessStack` hook;
    /// base no-op).
    pub fn base_final_process_stack(
        &mut self,
        _stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _path: Option<&str>,
    ) {
    }

    /// Final process over a list and its blocks (Java
    /// `finalProcessAll`).
    pub fn final_process_all(
        &mut self,
        parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        if self.do_not_process_ifs {
            return;
        }
        self.final_process(parent, list, level, local_data, path);
        // Snapshot block indices; recurse into each block's
        // subs (Java iterates the same live list).
        let mut block_indices: Vec<usize> = Vec::new();
        for (i, item) in list.iter().enumerate() {
            if is_block_item(item.as_ref()) {
                block_indices.push(i);
            }
        }
        for idx in block_indices {
            let Some(subs) = block_subs_mut(&mut list[idx]) else {
                continue;
            };
            // SAFETY of aliasing: subs borrow list[idx] only;
            // parent reference is re-derived per sub below via
            // a clone-free workaround: final_process_all does
            // not read `parent` in the base implementation.
            let _ = parent;
            for sub in subs {
                self.final_process_all(None, sub, level + 1, local_data, path);
            }
        }
        self.final_process_after(list, level, local_data, path);
    }

    /// Final process of one list (Java `finalProcess`).
    #[allow(
        clippy::expect_used,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "Java finalProcess phases kept sequential"
    )]
    pub fn base_final_process(
        &mut self,
        _parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        _level: i32,
        _local_data: &mut FinalProcessLocalData,
        _path: Option<&str>,
    ) {
        if self.skip_base_final_process {
            // FLEX-282 D3 seam: IR base final_process at
            // the AVM2 conversion boundary runs instead.
            return;
        }
        // Flatten constant branches first (Java comment).
        let mut i = 0;
        while i < list.len() {
            let is_true_if = list[i]
                .as_any()
                .downcast_ref::<IfItem>()
                .is_some_and(|ifi| ifi.expression.as_any().downcast_ref::<TrueItem>().is_some());
            if is_true_if {
                let mut removed = list.remove(i);
                let Some(ifi) = removed.as_any_mut().downcast_mut::<IfItem>() else {
                    unreachable!("checked above");
                };
                // Move (not clone) the branch items out of
                // the owned box (FLEX-248).
                let on_true: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut ifi.on_true);
                let count = on_true.len();
                for (offset, item) in on_true.into_iter().enumerate() {
                    list.insert(i + offset, item);
                }
                // Java: i-- then loop increments; with the
                // inserted items re-scanned from i. Equivalent:
                // stay at i when anything was inserted.
                if count == 0 {
                    i += 1;
                }
                continue;
            }
            i += 1;
        }

        let mut to_delete = vec![false; list.len()];
        for i in 0..list.len() {
            if list[i].as_any().downcast_ref::<ForItem>().is_some() {
                let expr_line = list[i].get_line();
                if expr_line > 0 && i > 0 {
                    let prev_line = list[i - 1].get_line();
                    let prev_is_loop = as_loop_item(list[i - 1].as_ref()).is_some();
                    if prev_line == expr_line && !prev_is_loop {
                        let taken = list[i - 1].clone_box();
                        to_delete[i - 1] = true;
                        let fori = list[i]
                            .as_any_mut()
                            .downcast_mut::<ForItem>()
                            .expect("checked");
                        match fori.first_commands.as_mut() {
                            Some(first) => first.insert(0, taken),
                            None => fori.first_commands = Some(vec![taken]),
                        }
                    }
                }
                continue;
            }
            let is_while = list[i].as_any().downcast_ref::<WhileItem>().is_some();
            if !is_while {
                continue;
            }
            let while_expr_line = list[i].get_line();
            if while_expr_line == 0 {
                continue;
            }
            // Collect preceding same-line items (Java).
            let mut for_first: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            let mut j = i;
            while j > 0 {
                let prev = &list[j - 1];
                if prev.get_line() == while_expr_line && as_loop_item(prev.as_ref()).is_none() {
                    for_first.push(prev.clone_box());
                    to_delete[j - 1] = true;
                    j -= 1;
                } else {
                    break;
                }
            }
            for_first.reverse();
            // Trailing same-line while commands.
            let mut for_final: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            let whi_commands_len = list[i]
                .as_any()
                .downcast_ref::<WhileItem>()
                .and_then(|whi| whi.commands.as_ref().map(Vec::len))
                .unwrap_or(0);
            let mut k = whi_commands_len;
            while k > 0 {
                let idx = k - 1;
                let (line_matches, is_loop) = {
                    let whi = list[i]
                        .as_any()
                        .downcast_ref::<WhileItem>()
                        .expect("checked");
                    let commands = whi.commands.as_ref().expect("checked");
                    (
                        commands[idx].get_line() == while_expr_line,
                        as_loop_item(commands[idx].as_ref()).is_some(),
                    )
                };
                if line_matches && !is_loop {
                    let whi = list[i]
                        .as_any_mut()
                        .downcast_mut::<WhileItem>()
                        .expect("checked");
                    let taken = whi.commands.as_mut().expect("checked").remove(idx);
                    for_final.insert(0, taken);
                    k -= 1;
                } else {
                    break;
                }
            }
            if for_first.is_empty() && for_final.is_empty() {
                continue;
            }
            if for_first.len() > 1 || for_final.len() > 1 {
                // Put back (Java).
                for (offset, _) in for_first.iter().enumerate() {
                    if i > offset {
                        to_delete[i - 1 - offset] = false;
                    }
                }
                let whi = list[i]
                    .as_any_mut()
                    .downcast_mut::<WhileItem>()
                    .expect("checked");
                if let Some(commands) = whi.commands.as_mut() {
                    commands.extend(for_final);
                } else {
                    whi.commands = Some(for_final);
                }
            } else {
                let whi_empty = list[i]
                    .as_any()
                    .downcast_ref::<WhileItem>()
                    .is_some_and(|whi| whi.commands.as_ref().is_none_or(Vec::is_empty));
                if whi_empty && for_first.is_empty() {
                    let whi = list[i]
                        .as_any_mut()
                        .downcast_mut::<WhileItem>()
                        .expect("checked");
                    if let Some(commands) = whi.commands.as_mut() {
                        commands.extend(for_final);
                    } else {
                        whi.commands = Some(for_final);
                    }
                } else {
                    // Convert while -> for.
                    let mut boxed = list.remove(i);
                    let Some(whi) = boxed.as_any_mut().downcast_mut::<WhileItem>() else {
                        unreachable!("checked above");
                    };
                    let mut expr_items = whi.expression.take().unwrap_or_default();
                    let last_expr = expr_items
                        .pop()
                        .unwrap_or_else(|| Box::new(TrueItem::new(None, None, None)));
                    let mut first_commands = for_first;
                    first_commands.extend(expr_items);
                    let for_item = ForItem::new(
                        self.dialect.clone(),
                        whi.get_src(),
                        whi.get_line_start_item(),
                        whi.loop_ref().clone(),
                        Some(first_commands),
                        last_expr,
                        Some(for_final),
                        whi.commands.take(),
                    );
                    list.insert(i, Box::new(for_item));
                }
            }
        }
        // Delete marked items (indices still refer to the
        // pre-deletion list positions except the for-first
        // removal above, which resets the flags).
        let mut idx = to_delete.len();
        while idx > 0 {
            idx -= 1;
            if to_delete[idx] && idx < list.len() {
                list.remove(idx);
            }
        }
    }

    /// Final process after (Java `finalProcessAfter` hook).
    pub fn base_final_process_after(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        _local_data: &mut FinalProcessLocalData,
        _path: Option<&str>,
    ) {
        if self.skip_base_final_process {
            // FLEX-282 D3 seam: IR base after-process at
            // the AVM2 conversion boundary runs instead.
            return;
        }
        if list.len() >= 2 {
            let last_is_exit_pop = {
                let last_exit = &list[list.len() - 1];
                is_exit_item(last_exit.as_ref())
                    && last_exit
                        .base()
                        .value
                        .as_ref()
                        .is_some_and(|value| value.as_any().downcast_ref::<PopItem>().is_some())
            };
            if last_is_exit_pop && is_block_item(list[list.len() - 2].as_ref()) {
                let exit_item = list[list.len() - 1].clone_box();
                let block_index = list.len() - 2;
                if Self::process_sub_blk(&mut list[block_index], Some(exit_item.as_ref())) {
                    list.pop();
                }
            }
        }
        self.restructure_while_true_continue_outer(list);
        if level == 0 {
            Self::eliminate_redundant_labeled_breaks(
                list,
                &HashSet::new(),
                None,
                &HashSet::new(),
                self,
            );
            Self::remove_trailing_continues(list);
        }
    }
}
