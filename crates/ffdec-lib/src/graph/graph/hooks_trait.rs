// SPDX-License-Identifier: LGPL-3.0-or-later
//! Subclass hook overrides for `Graph` (Java virtual
//! dispatch: `AVM2Graph` overrides these protected
//! `Graph` methods). The port's `Graph` base bodies
//! live on as `base_*` methods; every default here
//! delegates to them, and the `Graph` dispatchers in
//! `hooks`/`hooks_dispatch` consult the installed
//! hooks object first. Signatures mirror the port's
//! existing hook-shaped methods (which already adapt
//! several Java signatures, e.g. `check_loop`).

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

/// Overridable `Graph` hooks (Java protected methods
/// overridden by subclasses such as `AVM2Graph`).
pub trait GraphHooks: GraphHooksCheck {
    /// Concrete type as `Any` (supports Java downcasts
    /// of the hooks object, e.g. `ActionGraph`).
    fn as_any(&self) -> &dyn Any;

    /// Java `canResolvePopsAfterExitIfs`.
    fn can_resolve_pops_after_exit_ifs(&self, graph: &Graph) -> bool {
        graph.base_can_resolve_pops_after_exit_ifs()
    }

    /// Java `getShortCircuitRightSide`.
    fn get_short_circuit_right_side(
        &self,
        graph: &Graph,
        commands: &[Box<dyn GraphTargetItem>],
    ) -> Option<Box<dyn GraphTargetItem>> {
        graph.base_get_short_circuit_right_side(commands)
    }

    /// Java `canBeBreakCandidate`.
    fn can_be_break_candidate(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        graph.base_can_be_break_candidate(local_data, part, throw_states)
    }

    /// Java `beforeGetLoops`. The local-data cell is
    /// passed (not a shared borrow) because the AVM2
    /// override mutates `AVM2LocalData` fields through
    /// it, as Java does through the aliased reference.
    fn before_get_loops(
        &self,
        graph: &mut Graph,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        graph.base_before_get_loops(&*local_data.borrow(), path, all_parts, throw_states);
    }

    /// Java `afterGetLoops`.
    fn after_get_loops(
        &self,
        graph: &Graph,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
    ) {
        graph.base_after_get_loops(&*local_data.borrow(), path, all_parts);
    }

    /// Java `canHandleVisited`.
    fn can_handle_visited(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        graph.base_can_handle_visited(local_data, part)
    }

    /// Java `isPartReturnOnly`.
    fn is_part_return_only(&self, graph: &Graph, part: &GraphPartRef) -> bool {
        graph.base_is_part_return_only(part)
    }

    /// Java `canUsePrecontinue`.
    fn can_use_precontinue(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        graph.base_can_use_precontinue(local_data, loop_)
    }

    /// Java `canHandleLoop`.
    fn can_handle_loop(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> bool {
        graph.base_can_handle_loop(local_data, part, loops, throw_states)
    }

    /// Java `getNextParts`.
    fn get_next_parts(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Vec<GraphPartRef> {
        graph.base_get_next_parts(local_data, part)
    }

    /// Java `checkPart`.
    fn check_part(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        graph.base_check_part(local_data, prev, part)
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, graph: &Graph, part: &GraphPartRef) -> bool {
        graph.base_is_part_empty(part)
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        last_loop_id: i64,
    ) {
        graph.base_process_other(list, last_loop_id);
    }

    /// Java `getPrintedChildren`.
    fn get_printed_children(
        &self,
        graph: &Graph,
        item: &dyn GraphTargetItem,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        graph.base_get_printed_children(item)
    }

    /// Java `checkLoop` (loop-item replacement;
    /// `None` = Java null, loop item is dropped).
    #[allow(
        clippy::too_many_arguments,
        reason = "Java checkLoop arity (output, loopItem, localData, loops, throwStates, stack) plus the graph receiver"
    )]
    fn check_loop_item(
        &self,
        graph: &Graph,
        output: &CmdList,
        loop_item: &dyn crate::graph::model::loop_item::LoopItem,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        stack: &mut TranslateStack,
    ) -> Option<Box<dyn GraphTargetItem>> {
        graph.base_check_loop_item(output, loop_item, local_data, loops, throw_states, stack)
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
        graph.base_final_process(parent, list, level, local_data, path);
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
        graph.base_final_process_after(list, level, local_data, path);
    }

    /// Java `getFinalData`.
    fn get_final_data(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        graph.base_get_final_data(local_data, loops, throw_states)
    }

    /// Java `backupWalkedLocalData`.
    fn backup_walked_local_data(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        graph.base_backup_walked_local_data(local_data)
    }

    /// Java `restoreWalkedLocalData` (cell because the
    /// AVM2 override mutates the parsed-exception lists
    /// in place, like Java's shared lists).
    fn restore_walked_local_data(
        &self,
        graph: &Graph,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        graph.base_restore_walked_local_data(local_data, backup);
    }

    /// Java `prepareBranchLocalData`.
    fn prepare_branch_local_data(
        &self,
        graph: &Graph,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
    ) -> Rc<RefCell<dyn BaseLocalData>> {
        graph.base_prepare_branch_local_data(local_data)
    }

    /// Java `checkSwitch`.
    fn check_switch(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        switch_item: &mut SwitchItem,
        other_sides: &[Box<dyn GraphTargetItem>],
        output: &CmdList,
    ) {
        graph.base_check_switch(local_data, switch_item, other_sides, output);
    }

    /// Java `partIsSwitch`.
    fn part_is_switch(&self, graph: &Graph, part: &GraphPartRef) -> bool {
        graph.base_part_is_switch(part)
    }

    /// Java `getIndependentSwitchCaseTail`.
    fn get_independent_switch_case_tail(
        &self,
        graph: &Graph,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        graph.base_get_independent_switch_case_tail(cases, loops, throw_states)
    }

    /// Java `getThrowStates`. Takes the mutable graph
    /// and the local-data cell because the AVM2
    /// override computes code stats and splits parts
    /// (Java mutates both through aliased references).
    fn get_throw_states(
        &self,
        graph: &mut Graph,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        graph.base_get_throw_states(&*local_data.borrow(), all_parts)
    }
    /// Java `makeAllCommands`.
    fn make_all_commands(
        &self,
        graph: &Graph,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        graph.base_make_all_commands(commands, stack);
    }

    /// Java `makeAllBranchCommands`.
    fn make_all_branch_commands_cmd(
        &self,
        graph: &Graph,
        list: &CmdList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        graph.base_make_all_branch_commands_cmd(list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
    ) -> Option<Box<dyn GraphTargetItem>> {
        graph.base_get_if_expression(local_data, stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(&self, graph: &Graph, ternar: TernarOpItem) -> Box<dyn GraphTargetItem> {
        graph.base_handle_ternar(ternar)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &Graph, all_blocks: &[GraphPartRef]) {
        graph.base_check_graph(all_blocks);
    }

    /// Java `prepareShortCircuitCondition`.
    fn prepare_short_circuit_condition(
        &self,
        graph: &Graph,
        condition: Box<dyn GraphTargetItem>,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) -> Box<dyn GraphTargetItem> {
        graph.base_prepare_short_circuit_condition(condition, output, stack)
    }

    /// Java `hasSharedOperandStack`.
    fn has_shared_operand_stack(&self, graph: &Graph) -> bool {
        graph.base_has_shared_operand_stack()
    }

    /// Java `supportsLabeledBreaksAndContinues`.
    fn supports_labeled_breaks_and_continues(&self, graph: &Graph) -> bool {
        graph.base_supports_labeled_breaks_and_continues()
    }

    /// Java `checkIp`.
    fn check_ip(&self, graph: &Graph, ip: i32) -> i32 {
        graph.base_check_ip(ip)
    }

    /// Java `prepareSecondPass`.
    fn prepare_second_pass(
        &self,
        graph: &mut Graph,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        list: &[Box<dyn GraphTargetItem>],
    ) -> Option<crate::graph::second_pass_data::SecondPassData> {
        graph.base_prepare_second_pass(local_data, loops, throw_states, list)
    }

    /// Java `finalProcessStack`.
    fn final_process_stack(
        &self,
        graph: &mut Graph,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        path: Option<&str>,
    ) {
        graph.base_final_process_stack(stack, output, path);
    }

    /// Java `getSubGraphs`.
    fn get_sub_graphs(&self, graph: &Graph) -> Vec<(String, Graph)> {
        graph.base_get_sub_graphs()
    }
}
