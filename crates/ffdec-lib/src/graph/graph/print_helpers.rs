// SPDX-License-Identifier: LGPL-3.0-or-later
//! Print-graph hooks and small helpers of `Graph` (split of
//! `Graph.java`): loop-boundary predicates, short-circuit
//! operand helpers, pop/stack-operation scans, and the
//! continues-command search (Rust adaptation of the aliasing
//! `getContinuesCommands` — see `count_continues_commands`).
//!
//! Java `==` identity checks on parts are `Rc::ptr_eq`;
//! `instanceof` checks are concrete downcasts; Java debug
//! prints are dropped.

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::block::is_block_item;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

impl Graph {
    /// Whether the part is a loop continue/break/precontinue of
    /// an active loop (Java `partIsLoopContBrePre`).
    pub fn part_is_loop_cont_bre_pre(
        &self,
        part: &GraphPartRef,
        loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> bool {
        for el in loops {
            let borrowed = el.borrow();
            if borrowed.phase == 1
                && (opt_ptr_eq(borrowed.loop_break.as_ref(), part)
                    || opt_ptr_eq(borrowed.loop_continue.as_ref(), part)
                    || opt_ptr_eq(borrowed.loop_pre_continue.as_ref(), part))
            {
                return true;
            }
        }
        false
    }

    /// Whether a break may reach the destination of an empty
    /// jump exit directly (Java `isLoopBreakTarget`).
    pub fn is_loop_break_target(
        &self,
        boundary: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> bool {
        let Some(code) = &self.code else {
            return boundary.is_some_and(|b| Rc::ptr_eq(b, part));
        };
        if boundary.is_some_and(|b| Rc::ptr_eq(b, part)) {
            return true;
        }
        let mut boundary = boundary.cloned();
        while let Some(current) = boundary.clone() {
            let (start, end, next_count) = {
                let borrowed = current.borrow();
                (borrowed.start, borrowed.end, borrowed.next_parts.len())
            };
            if start != end
                || start < 0
                || start >= code.size()
                || !code.get(start).is_jump()
                || next_count != 1
            {
                break;
            }
            let next = current.borrow().next_parts[0].clone();
            if Rc::ptr_eq(&next, part) {
                return true;
            }
            boundary = Some(next);
        }
        false
    }

    /// Whether the part can be a loop continue (Java
    /// `canHandleLoop` hook; base true).
    pub fn base_can_handle_loop(
        &self,
        _local_data: &dyn BaseLocalData,
        _part: &GraphPartRef,
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> bool {
        true
    }

    /// Whether the loop's shared tail can move into a for
    /// increment clause (Java `canUsePrecontinue` hook; base
    /// true).
    pub fn base_can_use_precontinue(
        &self,
        _local_data: &dyn BaseLocalData,
        _loop: &LoopRef,
    ) -> bool {
        true
    }

    /// Whether the part can be checked over the visited list
    /// (Java `canHandleVisited` hook; base true).
    pub fn base_can_handle_visited(
        &self,
        _local_data: &dyn BaseLocalData,
        _part: &GraphPartRef,
    ) -> bool {
        true
    }

    /// Whether the part leads only through metadata/jumps to a
    /// value-less return (Java `isPartReturnOnly` hook; base
    /// false).
    pub fn base_is_part_return_only(&self, _part: &GraphPartRef) -> bool {
        false
    }

    /// Whether items can be comma-ised (Java final
    /// `canBeCommaised`): no block items.
    #[must_use]
    pub fn can_be_commaised(list: &[crate::ir::node::Node]) -> bool {
        !list.iter().any(|item| is_block_item(item.as_ref()))
    }

    /// If-expression from the stack (Java `getIfExpression`
    /// hook; base pops).
    pub fn base_get_if_expression(
        &self,
        _local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<crate::ir::node::Node>,
    ) -> Option<Box<dyn GraphTargetItem>> {
        stack.pop()
    }

    /// Whether the part is a terminal exit (Java
    /// `isTerminalExitPart`).
    pub fn is_terminal_exit_part(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        let Some(code) = &self.code else {
            return false;
        };
        let end = part.borrow().end;
        if end < 0 || end >= code.size() || !self.get_next_parts(local_data, part).is_empty() {
            return false;
        }
        if !code.get(end).is_exit() {
            return false;
        }
        for ts in throw_states {
            if ts.state != 1 && crate::graph::graph_part::contains_part(&ts.throwing_parts, part) {
                return false;
            }
        }
        true
    }

    /// Left side for short-circuit matching (Java
    /// `getShortCircuitLeftSide`).
    pub fn get_short_circuit_left_side(
        &self,
        previous: Box<dyn GraphTargetItem>,
        condition: &dyn GraphTargetItem,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) -> Box<dyn GraphTargetItem> {
        if let Some(duplicate) = condition.as_any().downcast_ref::<DuplicateItem>()
            && let Some(assignment) = output
                .last()
                .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
            && assignment.temp_index == duplicate.temp_index
        {
            output.pop();
            stack.move_to_stack(output);
            return previous.get_through_duplicate();
        }
        // A saved value can have statements between evaluation
        // and this use; keep the read when it cannot inline.
        if temp_index_of(previous.as_ref()).is_some() {
            previous
        } else {
            previous.get_through_duplicate()
        }
    }

    /// Whether a command can precede the final value in a
    /// short-circuit comma expression (Java
    /// `isShortCircuitExpression`).
    #[must_use]
    pub fn is_short_circuit_expression(item: &dyn GraphTargetItem) -> bool {
        !is_block_item(item)
    }

    /// Right operand of a short-circuit branch (Java
    /// `getShortCircuitRightSide`): `[Pop, exprs..., Push v]`
    /// discards the left operand and leaves `v` (comma-wrapped
    /// with the middle expressions when present).
    #[must_use]
    pub fn base_get_short_circuit_right_side(
        &self,
        commands: &[crate::ir::node::Node],
    ) -> Option<Box<dyn GraphTargetItem>> {
        let last_index = commands.len().checked_sub(1)?;
        if last_index < 1
            || commands[0].as_any().downcast_ref::<PopItem>().is_none()
            || commands[last_index]
                .as_any()
                .downcast_ref::<PushItem>()
                .is_none()
            || !commands[1..last_index]
                .iter()
                .all(|item| Self::is_short_circuit_expression(item.as_ref()))
        {
            return None;
        }
        let push = commands[last_index].as_any().downcast_ref::<PushItem>()?;
        let right_side = push.value()?.clone_box();
        if last_index > 1 {
            let mut right_commands: Vec<Box<dyn GraphTargetItem>> = commands[1..last_index]
                .iter()
                .map(|item| item.clone_box())
                .collect();
            right_commands.push(right_side.clone_box());
            return Some(Box::new(CommaExpressionItem::new(
                self.dialect.clone(),
                None,
                right_side.base().line_start_item.clone(),
                right_commands,
            )));
        }
        Some(right_side)
    }

    /// Restores a dialect-cached operand for short-circuit
    /// matching (Java `prepareShortCircuitCondition` hook; base
    /// identity).
    pub fn base_prepare_short_circuit_condition(
        &self,
        condition: Box<dyn GraphTargetItem>,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _stack: &mut TranslateStack,
    ) -> Box<dyn GraphTargetItem> {
        condition
    }

    /// Whether the operand stack is shared (Java
    /// `hasSharedOperandStack` hook; base false).
    #[must_use]
    pub fn base_has_shared_operand_stack(&self) -> bool {
        false
    }

    /// Creates a translate stack for a branch (Java private
    /// `createTranslateStack`).
    #[must_use]
    pub fn create_translate_stack(&self, path: Option<&str>) -> TranslateStack {
        let mut stack = TranslateStack::new(path.map(str::to_string));
        stack.preserve_stack_on_script_end = self.has_shared_operand_stack();
        stack
    }

    /// Moves all stack items into a shared command list (Java
    /// `makeAllCommands` on a `CmdList`).
    pub fn make_all_commands_cmd(&self, list: &CmdList, stack: &mut TranslateStack) {
        let mut drained: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        stack.finish_block_make_branch(&mut drained, true);
        cmd_extend_plain(list, drained);
    }

    /// Checks out a command list into the stack's connected
    /// output (Java `setConnectedOutput` aliasing; see module
    /// doc).
    pub fn stack_set_connected(
        &self,
        stack: &mut TranslateStack,
        list: &CmdList,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev_size: usize,
    ) {
        // Rebinding the same cell while its checkout is pending:
        // restore into the cell first so the take below re-checks
        // out pending + directly pushed items in Java order.
        if stack
            .connected_origin
            .as_ref()
            .is_some_and(|origin| Rc::ptr_eq(origin, list))
        {
            self.stack_restore_connected(stack, list);
        }
        stack.set_connected_output(
            prev_size,
            crate::graph::graph::cmd_list::cmd_take_nodes(list),
            Some(local_data.clone()),
        );
        stack.connected_origin = Some((*list).clone());
    }

    /// Restores the connected output back into its list cell.
    /// Items translated directly into the cell between
    /// checkout and restore stay after the restored items
    /// (Java lists alias, so both streams interleave in one
    /// list; nothing is dropped).
    pub fn stack_restore_connected(&self, stack: &mut TranslateStack, list: &CmdList) {
        stack.connected_origin = None;
        if let Some(items) = stack.take_connected_output() {
            let mut borrowed = list.borrow_mut();
            let existing = borrowed.take_all();
            for item in items {
                borrowed.add(item);
            }
            for item in existing {
                borrowed.add(item);
            }
        }
    }

    /// Check before decompiling the next section (Java `check`
    /// hook; base returns null = continue processing).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 21-argument Java check hook"
    )]
    pub fn base_check(
        &self,
        _cx: &mut PrintCx<'_>,
        _current_ret: &CmdList,
        _code: &Rc<dyn GraphSource>,
        _stack: &mut TranslateStack,
        _parent: Option<&GraphPartRef>,
        _part: &GraphPartRef,
        _stop_part: &[GraphPartRef],
        _stop_part_kind: &[StopPartKind],
        _output: &CmdList,
        _current_loop: Option<&LoopRef>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        None
    }

    /// Check before processing with output (Java
    /// `checkPartOutput` hook; base false = continue).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 21-argument Java checkPartOutput hook"
    )]
    pub fn base_check_part_output(
        &self,
        _cx: &mut PrintCx<'_>,
        _current_ret: &CmdList,
        _stack: &mut TranslateStack,
        _parent: Option<&GraphPartRef>,
        _part: &GraphPartRef,
        _stop_part: &[GraphPartRef],
        _stop_part_kind: &[StopPartKind],
        _current_loop: Option<&LoopRef>,
        _recursion_level: i32,
    ) -> bool {
        false
    }

    /// Check of part with output (Java `checkPartWithOutput`;
    /// base delegates to `checkPart`).
    pub fn base_check_part_with_output(
        &self,
        _output: &CmdList,
        _stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        _all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        self.check_part(&*local_data.borrow(), prev, part)
    }
}
