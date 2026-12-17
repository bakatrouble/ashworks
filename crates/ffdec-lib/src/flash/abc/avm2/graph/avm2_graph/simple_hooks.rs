// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple `AVM2Graph` hook overrides:
//! `canResolvePopsAfterExitIfs`,
//! `getShortCircuitRightSide`, `canBeBreakCandidate`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;

impl GraphHooksCheck for Avm2Graph {
    /// Java `checkPartOutput`.
    fn check_part_output(
        &self,
        graph: &mut Graph,
        cx: &mut crate::graph::graph::print_state::PrintCx<'_>,
        current_ret: &crate::graph::graph::cmd_list::CmdList,
        stack: &mut TranslateStack,
        _parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        _current_loop: Option<&LoopRef>,
        recursion_level: i32,
    ) -> bool {
        self.check_part_output_hook(
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        )
    }

    /// Java `check`.
    fn check(
        &self,
        graph: &mut Graph,
        cx: &mut crate::graph::graph::print_state::PrintCx<'_>,
        current_ret: &crate::graph::graph::cmd_list::CmdList,
        code: &Rc<dyn crate::graph::graph_source::GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &crate::graph::graph::cmd_list::CmdList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        self.check_impl(
            graph,
            cx,
            current_ret,
            code,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            output,
            current_loop,
        )
    }

    /// Java `checkPartWithOutput`.
    fn check_part_with_output(
        &self,
        _graph: &Graph,
        output: &crate::graph::graph::cmd_list::CmdList,
        stack: &mut TranslateStack,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        _all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        self.check_part_with_output_hook(output, stack, local_data, prev, part)
    }
}

impl GraphHooks for Avm2Graph {
    /// Java `canResolvePopsAfterExitIfs` (always true).
    fn can_resolve_pops_after_exit_ifs(&self, _graph: &Graph) -> bool {
        true
    }

    /// Java `getShortCircuitRightSide`.
    fn get_short_circuit_right_side(
        &self,
        graph: &Graph,
        commands: &[Box<dyn GraphTargetItem>],
    ) -> Option<Box<dyn GraphTargetItem>> {
        self.get_short_circuit_right_side_impl(graph, commands)
    }

    /// Java `beforeGetLoops`.
    fn before_get_loops(
        &self,
        graph: &mut Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        self.before_get_loops_impl(graph, local_data, path, all_parts, throw_states);
    }

    /// Java `afterGetLoops`.
    fn after_get_loops(
        &self,
        _graph: &Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        _all_parts: &[GraphPartRef],
    ) {
        self.after_get_loops_impl(local_data);
    }

    /// Java `getThrowStates`.
    fn get_throw_states(
        &self,
        graph: &mut Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        let mut borrowed = local_data.borrow_mut();
        let Some(avm2_data) = borrowed
            .as_any_mut()
            .downcast_mut::<crate::flash::abc::avm2_local_data::Avm2LocalData>()
        else {
            return Vec::new();
        };
        self.get_throw_states_impl(graph, avm2_data, all_parts)
    }

    /// Java `canHandleVisited`.
    fn can_handle_visited(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        self.can_handle_visited_impl(graph, local_data, part)
    }

    /// Java `isPartReturnOnly`.
    fn is_part_return_only(&self, _graph: &Graph, part: &GraphPartRef) -> bool {
        self.is_part_return_only_impl(part)
    }

    /// Java `canUsePrecontinue`.
    fn can_use_precontinue(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        self.can_use_precontinue_impl(local_data, loop_)
    }

    /// Java `canHandleLoop`.
    fn can_handle_loop(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> bool {
        self.can_handle_loop_impl(local_data, part, loops)
    }

    /// Java `partIsSwitch`.
    fn part_is_switch(&self, _graph: &Graph, part: &GraphPartRef) -> bool {
        self.part_is_switch_impl(part)
    }

    /// Java `getIndependentSwitchCaseTail`.
    fn get_independent_switch_case_tail(
        &self,
        _graph: &Graph,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        self.get_independent_switch_case_tail_impl(cases, loops.is_empty(), throw_states.is_empty())
    }

    /// Java `checkSwitch`.
    fn check_switch(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        switch_item: &mut crate::graph::model::switch_item::SwitchItem,
        other_sides: &[Box<dyn GraphTargetItem>],
        output: &crate::graph::graph::cmd_list::CmdList,
    ) {
        let Some(data) = local_data
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>()
        else {
            return;
        };
        self.check_switch_impl(data, switch_item, other_sides, output);
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, _graph: &Graph, part: &GraphPartRef) -> bool {
        self.is_part_empty_impl(part)
    }

    /// Java `checkPart` (null-output dispatch).
    fn check_part(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        let data = local_data
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>()?;
        let mut scratch_stack = TranslateStack::new(None);
        self.check_part_with_output_impl(None, &mut scratch_stack, data, prev, part)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &Graph, all_blocks: &[GraphPartRef]) {
        self.check_graph_impl(graph, all_blocks);
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        _graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        last_loop_id: i64,
    ) {
        self.process_other_impl(list, last_loop_id);
    }

    /// Java `getPrintedChildren`.
    fn get_printed_children(
        &self,
        _graph: &Graph,
        item: &dyn GraphTargetItem,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        self.get_printed_children_impl(item)
    }

    /// Java `makeAllCommands`.
    fn make_all_commands(
        &self,
        graph: &Graph,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_impl(graph, commands, stack);
    }

    /// Java `makeAllBranchCommands`.
    fn make_all_branch_commands_cmd(
        &self,
        graph: &Graph,
        list: &crate::graph::graph::cmd_list::CmdList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        self.make_all_branch_commands_impl(graph, list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        _graph: &Graph,
        _local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
    ) -> Option<Box<dyn GraphTargetItem>> {
        self.get_if_expression_impl(stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(
        &self,
        _graph: &Graph,
        ternar: crate::graph::model::ternar_op_item::TernarOpItem,
    ) -> Box<dyn GraphTargetItem> {
        self.handle_ternar_impl(ternar)
    }

    /// Java `finalProcess`.
    fn final_process(
        &self,
        graph: &mut Graph,
        parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        self.final_process_impl(graph, parent, list, level, local_data, path);
    }

    /// Java `finalProcessAfter`.
    fn final_process_after(
        &self,
        graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        self.final_process_after_impl(graph, list, level, local_data, path);
    }

    /// Java `getFinalData`.
    fn get_final_data(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        _throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        self.get_final_data_impl(local_data, loops)
    }

    /// Java `backupWalkedLocalData`.
    fn backup_walked_local_data(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        self.backup_walked_impl(local_data)
    }

    /// Java `restoreWalkedLocalData`.
    fn restore_walked_local_data(
        &self,
        _graph: &Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        self.restore_walked_impl(local_data, backup);
    }

    /// Java `prepareBranchLocalData`.
    fn prepare_branch_local_data(
        &self,
        _graph: &Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    ) -> Rc<std::cell::RefCell<dyn BaseLocalData>> {
        self.prepare_branch_impl(local_data)
    }

    /// Java `checkLoop` (loop-item replacement).
    fn check_loop_item(
        &self,
        graph: &Graph,
        output: &crate::graph::graph::cmd_list::CmdList,
        loop_item: &dyn crate::graph::model::loop_item::LoopItem,
        local_data: &dyn BaseLocalData,
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
        stack: &mut TranslateStack,
    ) -> Option<Box<dyn GraphTargetItem>> {
        let data = local_data
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>()?;
        self.check_loop_impl(graph, output, loop_item, data, stack)
    }

    /// Java `canBeBreakCandidate`.
    fn can_be_break_candidate(
        &self,
        _graph: &Graph,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        self.can_be_break_candidate_impl(part, throw_states)
    }
}
