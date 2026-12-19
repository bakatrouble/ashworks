// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple `AVM2Graph` hook overrides.

use std::any::Any;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph::print_state::PrintCx;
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
        current_ret: &crate::ir::print_arena::StmtList,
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
        current_ret: &crate::ir::print_arena::StmtList,
        code: &Rc<dyn crate::graph::graph_source::GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &crate::ir::print_arena::StmtList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<crate::ir::Stmt>> {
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
        cx: &mut crate::graph::graph::print_state::PrintCx<'_>,
        output: &crate::ir::print_arena::StmtList,
        stack: &mut TranslateStack,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        _all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        self.check_part_with_output_hook(cx, output, stack, local_data, prev, part)
    }
}

impl GraphHooks for Avm2Graph {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Java `getShortCircuitRightSide`.
    fn get_short_circuit_right_side(
        &self,
        graph: &Graph,
        commands: &[crate::ir::Stmt],
    ) -> Option<crate::ir::ExprRef> {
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
        _local_data: &dyn BaseLocalData,
        _switch_item: &mut crate::ir::Stmt,
        _other_sides: &[crate::ir::ExprRef],
        _output: &crate::ir::print_arena::StmtList,
    ) {
        // Step-7 seam adapter (tracked in the design
        // doc): the setlocal-usage optimization keys on
        // source IPs that IR statements do not carry;
        // the switch keeps its scrutinee unchanged
        // until dual-runs confirm equivalence.
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, _graph: &Graph, part: &GraphPartRef) -> bool {
        self.is_part_empty_impl(part)
    }

    /// Java `checkPart` (null-output dispatch).
    fn check_part(
        &self,
        graph: &Graph,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        self.check_part_impl(graph, local_data, prev, part)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &Graph, all_blocks: &[GraphPartRef]) {
        self.check_graph_impl(graph, all_blocks);
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        _graph: &mut Graph,
        list: &mut Vec<crate::ir::Stmt>,
        last_loop_id: i64,
    ) {
        self.process_other_impl(list, last_loop_id);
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

    /// Java `makeAllCommands` on IR statements.
    fn make_all_commands_stmt(
        &self,
        graph: &Graph,
        cx: &mut crate::graph::graph::print_state::PrintCx<'_>,
        commands: &mut Vec<crate::ir::Stmt>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_stmt_impl(graph, cx, commands, stack);
    }

    /// Java `makeAllBranchCommands`.
    fn make_all_branch_commands_cmd(
        &self,
        graph: &Graph,
        cx: &mut PrintCx<'_>,
        list: &crate::ir::print_arena::StmtList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        self.make_all_branch_commands_impl(graph, cx, list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        _graph: &Graph,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::ir::Stmt>,
    ) -> Option<crate::ir::ExprRef> {
        self.get_if_expression_impl(local_data, stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(
        &self,
        _graph: &Graph,
        condition: crate::ir::ExprRef,
        on_true: crate::ir::ExprRef,
        on_false: crate::ir::ExprRef,
    ) -> crate::ir::ExprRef {
        self.handle_ternar_impl(condition, on_true, on_false)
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
    ///
    /// Step-7 seam adapter (tracked in the design doc):
    /// the print-time enumeration/filtered-check
    /// recognition (`check_loop_impl`) is subsumed by
    /// the IR final-process enumeration re-check
    /// (`ir::final_process_avm2_enum`, which Java also
    /// runs), so the loop statement passes through
    /// unchanged until dual-runs confirm equivalence;
    /// the legacy recognition files are deleted with
    /// the seam if confirmed.
    fn check_loop_item(
        &self,
        _graph: &Graph,
        _output: &crate::ir::print_arena::StmtList,
        loop_item: &crate::ir::Stmt,
        _local_data: &dyn BaseLocalData,
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
        _stack: &mut TranslateStack,
    ) -> Option<crate::ir::Stmt> {
        Some(loop_item.clone())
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
