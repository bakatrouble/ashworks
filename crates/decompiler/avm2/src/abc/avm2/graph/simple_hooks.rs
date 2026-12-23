// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple `AVM2Graph` hook overrides.

use crate::abc::avm2::graph::check_hook::CheckImplInputs;
use crate::abc::avm2::graph::selector_saves::CheckPartOutputHookInputs;
use std::any::Any;
use std::rc::Rc;

use ffdec_graph::GraphContext;
use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::hooks::graph_hooks_base::{
    BaseCheckInputs, BaseCheckPartOutputInputs, BaseCheckPartWithOutputInputs,
};
use ffdec_graph::hooks::hooks_trait::GraphHooks;
use ffdec_graph::hooks::hooks_trait_check::GraphHooksCheck;
use ffdec_graph::loop_::LoopRef;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::throw_state::ThrowState;
use ffdec_graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::ir::print_arena::StmtList;
use ffdec_graph::item_arena::ItemId;

impl GraphHooksCheck for Avm2Graph {
    /// Java `checkPartOutput`.
    fn check_part_output(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckPartOutputInputs<'_>,
    ) -> bool {
        self.check_part_output_hook(CheckPartOutputHookInputs {
            graph,
            cx,
            current_ret: inputs.current_ret,
            stack,
            part: inputs.part,
            stop_part: inputs.stop_part,
            stop_part_kind: inputs.stop_part_kind,
            recursion_level: inputs.recursion_level,
        })
    }

    /// Java `check`.
    fn check(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckInputs<'_>,
    ) -> Option<Vec<ffdec_graph::ir::Stmt>> {
        self.check_avm2(
            graph,
            cx,
            stack,
            &CheckImplInputs {
                code: inputs.code,
                part: inputs.part,
                stop_part: inputs.stop_part,
                stop_part_kind: inputs.stop_part_kind,
                output: inputs.output,
            },
        )
    }

    /// Java `checkPartWithOutput`.
    fn check_part_with_output(
        &self,
        _graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckPartWithOutputInputs<'_>,
    ) -> Option<GraphPartRef> {
        Self::check_part_with_output_hook(
            cx,
            inputs.output,
            stack,
            inputs.local_data,
            inputs.prev,
            inputs.part,
        )
    }
}

impl GraphHooks for Avm2Graph {
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Java `getShortCircuitRightSide`.
    fn get_short_circuit_right_side(
        &self,
        graph: &GraphContext,
        commands: &[ffdec_graph::ir::Stmt],
    ) -> Option<ffdec_graph::ir::ExprRef> {
        self.get_short_circuit_right_side_avm2(graph, commands)
    }

    /// Java `beforeGetLoops`.
    fn before_get_loops(
        &self,
        graph: &mut GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        self.before_get_loops_avm2(graph, local_data, path, all_parts, throw_states);
    }

    /// Java `afterGetLoops`.
    fn after_get_loops(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        _all_parts: &[GraphPartRef],
    ) {
        self.after_get_loops_avm2(local_data);
    }

    /// Java `getThrowStates`.
    fn get_throw_states(
        &self,
        graph: &mut GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        let mut borrowed = local_data.borrow_mut();
        let Some(avm2_data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() else {
            return Vec::new();
        };
        self.get_throw_states_avm2(graph, avm2_data, all_parts)
    }

    /// Java `canHandleVisited`.
    fn can_handle_visited(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        self.can_handle_visited_avm2(graph, local_data, part)
    }

    /// Java `isPartReturnOnly`.
    fn is_part_return_only(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.is_part_return_only_avm2(part)
    }

    /// Java `canUsePrecontinue`.
    fn can_use_precontinue(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        self.can_use_precontinue_avm2(local_data, loop_)
    }

    /// Java `canHandleLoop`.
    fn can_handle_loop(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        _throw_states: &[ThrowState],
    ) -> bool {
        self.can_handle_loop_avm2(local_data, part, loops)
    }

    /// Java `partIsSwitch`.
    fn part_is_switch(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.is_switch_part_avm2(part)
    }

    /// Java `getIndependentSwitchCaseTail`.
    fn get_independent_switch_case_tail(
        &self,
        _graph: &GraphContext,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        self.get_independent_switch_case_tail_avm2(cases, loops.is_empty(), throw_states.is_empty())
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.is_part_empty_avm2(part)
    }

    /// Java `checkPart` (null-output dispatch).
    fn check_part(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        Self::check_part_avm2(graph, local_data, prev, part)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &GraphContext, all_blocks: &[GraphPartRef]) {
        self.check_graph_avm2(graph, all_blocks);
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        _graph: &mut GraphContext,
        list: &mut Vec<ffdec_graph::ir::Stmt>,
        last_loop_id: i64,
    ) {
        self.process_other_avm2(list, last_loop_id);
    }

    /// Java `makeAllCommands`.
    fn make_all_commands(
        &self,
        graph: &GraphContext,
        commands: &mut Vec<ItemId>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_avm2(graph, commands, stack);
    }

    /// Java `makeAllCommands` on IR statements.
    fn make_all_commands_stmt(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        commands: &mut Vec<ffdec_graph::ir::Stmt>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_stmt_avm2(graph, cx, commands, stack);
    }

    /// Java `makeAllBranchCommands`.
    fn make_all_branch_commands_cmd(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        list: &StmtList,
        stack: &mut TranslateStack,
        branches_leave_values: bool,
    ) {
        self.make_all_branch_commands_avm2(graph, cx, list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<ffdec_graph::ir::Stmt>,
    ) -> Option<ffdec_graph::ir::ExprRef> {
        self.get_if_expression_avm2(local_data, stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(
        &self,
        _graph: &GraphContext,
        condition: ffdec_graph::ir::ExprRef,
        on_true: ffdec_graph::ir::ExprRef,
        on_false: ffdec_graph::ir::ExprRef,
    ) -> ffdec_graph::ir::ExprRef {
        self.handle_ternar_avm2(&condition, &on_true, &on_false)
    }

    /// Java `getFinalData`.
    fn get_final_data(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        _throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        self.get_final_data_avm2(local_data, loops)
    }

    /// Java `backupWalkedLocalData`.
    fn backup_walked_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        self.backup_walked_avm2(local_data)
    }

    /// Java `restoreWalkedLocalData`.
    fn restore_walked_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        self.restore_walked_avm2(local_data, backup);
    }

    /// Java `prepareBranchLocalData`.
    fn prepare_branch_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    ) -> Rc<std::cell::RefCell<dyn BaseLocalData>> {
        self.prepare_branch_avm2(local_data)
    }

    /// Java `canBeBreakCandidate`.
    fn can_be_break_candidate(
        &self,
        _graph: &GraphContext,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        self.can_be_break_candidate_avm2(part, throw_states)
    }
}
