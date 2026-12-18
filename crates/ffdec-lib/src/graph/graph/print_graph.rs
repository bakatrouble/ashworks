// SPDX-License-Identifier: LGPL-3.0-or-later
//! `printGraph` of `Graph` (split of `Graph.java`): the graph
//! walk converting parts to target items, plus the `check` /
//! `checkPartOutput` / `checkPartWithOutput` hooks.
//!
//! Rust adaptations (documented): command lists alias through
//! shared `CmdList` cells (see `cmd_list.rs`); the connected
//! output is checked out of / restored into its cell around
//! stack operations (marks are lost on restore); `ret`
//! lists are always marked lists in Rust (Java distinguishes
//! plain lists in a few spots); the recursion-level guard
//! throws like Java's `TranslateException` (FLEX-247:
//! returning partial output let sibling branches
//! re-descend exponentially on over-deep bodies), and a
//! per-body work budgets (see `PRINT_CLONE_BUDGET`)
//! bounds the owned-box clone/reachability storms Java's aliasing
//! never pays.
//!
//! Branch sections live in `print_branches.rs`, loop
//! finalization in `handle_loop.rs`, switch handling in
//! `handle_switch.rs`.

use crate::ir::node::Node;
use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_len, cmd_list_new, cmd_push};
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_stack_ref::StackRef;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

thread_local! {
    static PRINT_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Per-body work budgets for `printGraph` (FLEX-247):
/// Java aliases items (O(1) per level); the owned-box
/// port deep-clones subtrees and re-walks reachability
/// per branch (measured: 413M clones on a corpus body
/// vs a legit max of ~250k). Exceeding either budget
/// raises the same typed failure as the Java depth
/// guard (`Graph.java:4748`) instead of grinding past
/// the corpus timeout.
const PRINT_CLONE_BUDGET: u64 = 2_000_000;
const PRINT_PATH_BUDGET: u64 = 5_000_000;

struct PrintBudgetGuard;

impl Drop for PrintBudgetGuard {
    fn drop(&mut self) {
        PRINT_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

impl Graph {
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "mirrors Java printGraph main loop, kept whole"
    )]
    pub(crate) fn print_graph_inner(
        &mut self,
        cx: &mut PrintCx<'_>,
        stack_in: &mut TranslateStack,
        parent_in: Option<GraphPartRef>,
        part_in: Option<GraphPartRef>,
        stop_part_in: Option<Vec<GraphPartRef>>,
        stop_part_kind_in: Option<Vec<StopPartKind>>,
        ret_in: Option<CmdList>,
        recursion_level: i32,
    ) -> CmdList {
        PRINT_DEPTH.with(|d| {
            if d.get() == 0 {
                crate::graph::graph_target_item::target_base::reset_work_counters();
            }
            d.set(d.get() + 1);
        });
        let _budget_guard = PrintBudgetGuard;
        let ret = ret_in.unwrap_or_else(cmd_list_new);
        let original_ret = ret.clone();
        // Java dereferences the code field throughout; a graph
        // without code (constructor allows it) yields the
        // accumulated output unchanged here.
        let Some(code) = self.code.clone() else {
            return original_ret;
        };

        let mut loop_stack: Vec<LoopLocalData> = Vec::new();
        let mut last_translated_part: Option<GraphPartRef> = None;
        let mut expression_stack_join: Option<GraphPartRef> = None;
        let mut linear_output_start: usize = 0;

        let mut state = PrintState::new();
        // Assigned from ret_local at each iteration start
        // (before any read).
        let mut current_ret: CmdList;
        let mut parent: Option<GraphPartRef> = parent_in;
        let mut part_in_loop: Option<GraphPartRef> = part_in;
        let mut stop_part: Vec<GraphPartRef> = stop_part_in.unwrap_or_default();
        let mut stop_part_kind: Vec<StopPartKind> = stop_part_kind_in.unwrap_or_default();
        let mut ret_local = ret;

        let mut stack_ref = StackRef::Borrowed(stack_in);

        'loop_print_graph: loop {
            assert!(
                crate::graph::graph_target_item::target_base::cloned_items() <= PRINT_CLONE_BUDGET
                    && crate::graph::graph_target_item::target_base::path_steps()
                        <= PRINT_PATH_BUDGET,
                "printGraph work budget exceeded (FLEX-247)."
            );
            // Java `Graph.java:4748`:
            // `throw new TranslateException("printGraph max recursion level reached.")`.
            // Panicking here surfaces as a typed
            // per-body failure in the batch seams
            // instead of aborting the process.
            assert!(
                recursion_level <= i32::try_from(cx.all_parts.len() + 1).unwrap_or(i32::MAX),
                "printGraph max recursion level reached."
            );
            let Some(current_part) = part_in_loop.clone() else {
                break 'loop_print_graph;
            };
            let Some(checked) = self.check_part_with_output(
                &ret_local,
                stack_ref.as_mut(),
                cx.local_data,
                parent.as_ref(),
                &current_part,
                cx.all_parts,
            ) else {
                break 'loop_print_graph;
            };
            let part = checked;
            state.precontinue_commands = cmd_list_new();

            let local_line_start = cx.local_data.borrow().line_start_instruction();
            let broke_out = self.check_loop_boundaries(
                cx,
                &mut state,
                stack_ref.as_mut(),
                &ret_local,
                &part,
                &code,
                local_line_start.as_ref(),
            );
            if broke_out {
                break 'loop_print_graph;
            }

            if self.check_stop_and_visited(
                cx,
                &mut state,
                &stop_part,
                &stop_part_kind,
                &ret_local,
                &part,
                &code,
                local_line_start.as_ref(),
                stack_ref.as_mut(),
            ) {
                break 'loop_print_graph;
            }
            // Java aliases currentRet = ret here.
            current_ret = ret_local.clone();
            state.s_pre_loop = Some(stack_ref.as_mut().clone());
            if state.is_loop {
                stack_ref = StackRef::Owned(Box::new(stack_ref.as_mut().clone()));
                // Java: clear the cloned stack_ref.as_mut() except a
                // branch-stack_ref.as_mut()-resistant top (no ported
                // implementors yet — see print_helpers note).
                stack_ref.as_mut().clear();
                let Some(loop_ref) = state.current_loop.clone() else {
                    // is_loop without a current loop cannot happen
                    // (set together above); skip item creation.
                    continue 'loop_print_graph;
                };
                let loop_item_box: Box<dyn GraphTargetItem> = Box::new(UniversalLoopItem::new(
                    self.dialect.clone(),
                    None,
                    local_line_start.clone(),
                    loop_ref,
                    Some(Vec::new()),
                ));
                state.loop_item = Some(loop_item_box.clone_box());
                cmd_push(&ret_local, loop_item_box);
                // currentRet aliases loopItem.commands in Java;
                // here the loop item's commands are taken at
                // handleLoop time, so currentRet is a fresh
                // cell and loop_item receives its contents then.
                current_ret = cmd_list_new();
                state.li = state.loop_item.as_ref().map(|item| item.clone_box());
                if state
                    .current_loop
                    .as_ref()
                    .is_some_and(|current| current.borrow().loop_pre_continue.is_some())
                    && !self.can_use_precontinue(
                        &*cx.local_data.borrow(),
                        state.current_loop.as_ref().expect("checked"),
                    )
                {
                    state
                        .current_loop
                        .as_ref()
                        .expect("checked")
                        .borrow_mut()
                        .loop_pre_continue = None;
                }
                if state
                    .current_loop
                    .as_ref()
                    .is_some_and(|current| current.borrow().loop_pre_continue.is_some())
                {
                    self.walk_precontinue(
                        cx,
                        &mut state,
                        &mut stop_part,
                        &mut stop_part_kind,
                        local_line_start.as_ref(),
                        recursion_level,
                    );
                }
            }

            let mut parse_next = true;
            let continues_expression = !state.is_loop
                && expression_stack_join
                    .as_ref()
                    .is_some_and(|join| Rc::ptr_eq(join, &part));
            if !continues_expression
                && (state.is_loop
                    || parent.is_none()
                    || parent.as_ref().is_some_and(|p| {
                        last_translated_part
                            .as_ref()
                            .is_none_or(|last| !Rc::ptr_eq(p, last))
                    })
                    || parent.as_ref().is_some_and(|p| {
                        let borrowed = p.borrow();
                        borrowed.next_parts.len() != 1
                            || !Rc::ptr_eq(&borrowed.next_parts[0], &part)
                    })
                    || part.borrow().refs.len() != 1
                    || !part.borrow().refs.first().is_some_and(|assigned| {
                        parent.as_ref().is_some_and(|p| Rc::ptr_eq(assigned, p))
                    }))
            {
                linear_output_start = cmd_len(&current_ret);
            }
            last_translated_part = None;
            expression_stack_join = None;
            {
                let mut borrowed = current_ret.borrow_mut();
                borrowed.clear_current_parts();
            }

            let output = cmd_list_new();
            current_ret.borrow().start_part(part.clone());
            {
                let marks = current_ret.borrow().current_parts().clone();
                let marks_snapshot: Vec<GraphPartRef> = marks.borrow().clone();
                output.borrow().start_parts(&marks_snapshot);
            }
            self.stack_set_connected(stack_ref.as_mut(), &current_ret, cx.local_data, 0);
            let stop = self.check_part_output(
                cx,
                &current_ret,
                stack_ref.as_mut(),
                parent.as_ref(),
                &part,
                &stop_part,
                &stop_part_kind,
                state.current_loop.as_ref(),
                recursion_level,
            );
            if stop {
                parse_next = false;
            } else if let Some(restart) = self.translate_into_output(
                cx,
                stack_ref.as_mut(),
                &part,
                &current_ret,
                &output,
                &code,
                linear_output_start,
            ) {
                part_in_loop = Some(restart);
                continue 'loop_print_graph;
            }

            if parse_next {
                let ret_check = self.check(
                    cx,
                    &current_ret,
                    &code,
                    stack_ref.as_mut(),
                    parent.as_ref(),
                    &part,
                    &stop_part,
                    &stop_part_kind,
                    &output,
                    state.current_loop.as_ref(),
                );
                if let Some(check_items) = ret_check {
                    if !check_items.is_empty() {
                        let mut borrowed = current_ret.borrow_mut();
                        for item in check_items {
                            borrowed.add(Node::from_legacy(item));
                        }
                    }
                    parse_next = false;
                } else {
                    let output_items = crate::graph::graph::cmd_list::cmd_snapshot(&output);
                    cmd_extend_plain(&current_ret, output_items);
                    last_translated_part = Some(part.clone());
                }
            }

            if parse_next {
                self.stack_set_connected(stack_ref.as_mut(), &current_ret, cx.local_data, 0);
                self.handle_part_branches(
                    cx,
                    &mut state,
                    stack_ref.as_mut(),
                    &part,
                    &parent,
                    &mut stop_part,
                    &mut stop_part_kind,
                    &mut current_ret,
                    &mut ret_local,
                    &mut expression_stack_join,
                    recursion_level,
                );
                if state.next_one_part.is_none()
                    && self.get_next_parts(&*cx.local_data.borrow(), &part).len() == 1
                {
                    state.next_one_part =
                        Some(self.get_next_parts(&*cx.local_data.borrow(), &part)[0].clone());
                }
                if self
                    .get_next_parts(&*cx.local_data.borrow(), &part)
                    .is_empty()
                {
                    self.make_all_commands_cmd(&current_ret, stack_ref.as_mut());
                }
                self.stack_restore_connected(stack_ref.as_mut(), &current_ret);
            }

            if let Some(next_part) = state.next_one_part.take() {
                if state.is_loop {
                    loop_stack.push(Self::snapshot_loop_data(
                        &state,
                        &part,
                        &stop_part,
                        &stop_part_kind,
                        &ret_local,
                        &current_ret,
                    ));
                }
                parent = Some(part.clone());
                part_in_loop = Some(next_part);
                state.reset_for_next_part();
                // Java rebinds ret = currentRet here (the
                // original list keeps the loop item; the body
                // accumulates in the commands list).
                ret_local = current_ret.clone();
                continue 'loop_print_graph;
            }

            if state.is_loop {
                loop_stack.push(Self::snapshot_loop_data(
                    &state,
                    &part,
                    &stop_part,
                    &stop_part_kind,
                    &ret_local,
                    &current_ret,
                ));
            }
            break 'loop_print_graph;
        }

        while let Some(loop_data) = loop_stack.pop() {
            if loop_data.is_loop
                && loop_data.loop_item.is_some()
                && loop_data.current_loop.is_some()
            {
                self.handle_loop(cx, loop_data, recursion_level);
            }
        }
        original_ret
    }
}
