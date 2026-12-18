// SPDX-License-Identifier: LGPL-3.0-or-later
//! Try-item assembly split of `checkTry` part B:
//! `TryAVM2Item` construction, nested-try merge,
//! continue merging, and the after-part print.

use crate::ir::node::Node;
use std::collections::HashMap;

use abc::structured::Exception;

use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;

/// Assembly inputs (Java `checkTry` locals).
pub(super) struct AssemblyCtx {
    /// Try commands.
    pub(super) try_commands: Vec<Box<dyn GraphTargetItem>>,
    /// Catched exceptions (finally may be appended
    /// by the caller for unnamed finally).
    pub(super) catched_exceptions: Vec<Exception>,
    /// Catch commands.
    pub(super) catch_commands: Vec<Vec<Box<dyn GraphTargetItem>>>,
    /// Finally commands.
    pub(super) finally_commands: Vec<Box<dyn GraphTargetItem>>,
    /// Finally target items (inlined finally body).
    pub(super) finally_target_items: Vec<Box<dyn GraphTargetItem>>,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<Exception>,
    /// Finally index (-1 when none).
    pub(super) finally_index: i32,
    /// Inlined-finally flag.
    pub(super) inlined_finally: bool,
    /// Finally-as-unnamed-exception flag.
    pub(super) finally_as_unnamed: bool,
    /// Part after the whole try construct.
    pub(super) after_part: Option<GraphPartRef>,
}

fn clone_items(items: &[Box<dyn GraphTargetItem>]) -> Vec<Box<dyn GraphTargetItem>> {
    items.iter().map(|item| item.clone_box()).collect()
}

impl Avm2Graph {
    /// Assembles the try item and prints the
    /// after part (Java `checkTry` tail).
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::unused_self,
        clippy::expect_used,
        reason = "faithful port of the Java checkTry assembly tail; Java instance method over Graph state; expect guards the checked inner-try shape"
    )]
    pub(super) fn assemble_try_item(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        stack: &mut TranslateStack,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        recursion_level: i32,
        ctx: AssemblyCtx,
    ) -> bool {
        let AssemblyCtx {
            try_commands,
            catched_exceptions,
            catch_commands,
            finally_commands,
            mut finally_target_items,
            finally_exception,
            finally_index,
            inlined_finally,
            finally_as_unnamed,
            after_part,
        } = ctx;
        let _ = finally_as_unnamed;
        let mut try_item = TryAvm2Item::new(
            Some(try_commands),
            catched_exceptions.clone(),
            catch_commands,
            Some(finally_commands),
            String::new(),
        );
        if inlined_finally {
            let parent_catch_commands = vec![std::mem::take(&mut finally_target_items)];
            let parent_catched = finally_exception.clone().into_iter().collect();
            let parent_try_commands = if catched_exceptions.is_empty()
                && try_item
                    .finally_commands
                    .as_ref()
                    .is_none_or(std::vec::Vec::is_empty)
            {
                try_item.try_commands.take().unwrap_or_default()
            } else {
                vec![Box::new(try_item) as Box<dyn GraphTargetItem>]
            };
            try_item = TryAvm2Item::new(
                Some(parent_try_commands),
                parent_catched,
                parent_catch_commands,
                Some(Vec::new()),
                String::new(),
            );
        }

        // Merge a lone nested try with this finally.
        let merged = {
            let inner_is_try = try_item.try_commands.as_ref().is_some_and(|commands| {
                commands.len() == 1 && commands[0].as_any().downcast_ref::<TryAvm2Item>().is_some()
            });
            if try_item.catch_commands.is_empty()
                && try_item
                    .finally_commands
                    .as_ref()
                    .is_some_and(|commands| !commands.is_empty())
                && inner_is_try
            {
                let sub_finally_empty = try_item
                    .try_commands
                    .as_ref()
                    .and_then(|commands| commands.first())
                    .and_then(|item| item.as_any().downcast_ref::<TryAvm2Item>())
                    .is_some_and(|sub_try| {
                        sub_try
                            .finally_commands
                            .as_ref()
                            .is_none_or(std::vec::Vec::is_empty)
                    });
                if sub_finally_empty {
                    let sub_try = try_item
                        .try_commands
                        .as_ref()
                        .and_then(|commands| commands.first())
                        .and_then(|item| item.as_any().downcast_ref::<TryAvm2Item>())
                        .cloned()
                        .expect("inner try checked above");
                    Some(TryAvm2Item::new(
                        sub_try
                            .try_commands
                            .as_ref()
                            .map(|commands| clone_items(commands)),
                        sub_try.catch_exceptions.clone(),
                        sub_try
                            .catch_commands
                            .iter()
                            .map(|commands| clone_items(commands))
                            .collect(),
                        try_item.finally_commands.take(),
                        String::new(),
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(merged_item) = merged {
            try_item = merged_item;
        }

        //----- Merge continues from catches/try BEGIN
        if let Some(commands) = try_item.try_commands.as_mut() {
            graph.process_ifs(commands);
        }
        if let Some(commands) = try_item.finally_commands.as_mut() {
            graph.process_ifs(commands);
        }
        for commands in &mut try_item.catch_commands {
            graph.process_ifs(commands);
        }

        let mut blocks: Vec<&mut Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(commands) = try_item.try_commands.as_mut() {
            blocks.push(commands);
        }
        for commands in &mut try_item.catch_commands {
            blocks.push(commands);
        }

        let mut all_cnt_bre_exit = true;
        for block in &blocks {
            if block.is_empty() {
                all_cnt_bre_exit = false;
                break;
            }
            let last = &block[block.len() - 1];
            let any = last.as_any();
            if !(is_exit_item(last.as_ref())
                || any.downcast_ref::<ContinueItem>().is_some()
                || any.downcast_ref::<BreakItem>().is_some()
                || any.downcast_ref::<GotoItem>().is_some())
            {
                all_cnt_bre_exit = false;
                break;
            }
        }
        if all_cnt_bre_exit {
            let mut loop_id_to_cnt_count: HashMap<i64, i32> = HashMap::new();
            let mut max_count_cnt: Option<Box<dyn GraphTargetItem>> = None;
            let mut max_count: i32 = 0;
            for block in &blocks {
                let last = &block[block.len() - 1];
                if let Some(cnt) = last.as_any().downcast_ref::<ContinueItem>() {
                    let entry = loop_id_to_cnt_count.entry(cnt.loop_id).or_insert(0);
                    *entry += 1;
                    if *entry > max_count {
                        max_count = *entry;
                        max_count_cnt = Some(last.clone_box());
                    }
                }
            }
            if let Some(max_item) = max_count_cnt {
                let max_loop_id = max_item
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .map_or(0, |cnt| cnt.loop_id);
                for block in &mut blocks {
                    if block.last().is_some_and(|last| {
                        last.as_any()
                            .downcast_ref::<ContinueItem>()
                            .is_some_and(|cnt| cnt.loop_id == max_loop_id)
                    }) {
                        block.pop();
                    }
                }
                current_ret.borrow_mut().add(Node::from_legacy(max_item));
            }
        }
        drop(blocks);
        //----- Merge continues from catches/try END

        current_ret
            .borrow_mut()
            .add(Node::from_legacy(Box::new(try_item)));

        if let Some(after) = &after_part {
            let double_push = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .is_some_and(|data| {
                        data.finally_indices_with_double_push
                            .contains(&finally_index)
                    })
            };
            if double_push {
                stack.push(Box::new(AnyItem::new()));
            }
            let after_clone = after.clone();
            graph.print_graph_inner(
                cx,
                stack,
                None,
                Some(after_clone),
                Some(stop_part.to_vec()),
                Some(stop_part_kind.to_vec()),
                Some(current_ret.clone()),
                recursion_level,
            );
        }
        true
    }
}
