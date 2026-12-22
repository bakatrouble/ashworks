// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple `AVM2Graph` hook overrides.

use crate::flash::abc::avm2::graph::avm2_graph::check_hook::CheckImplArgs;
use crate::flash::abc::avm2::graph::avm2_graph::selector_saves::CheckPartOutputHookArgs;
use std::any::Any;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph::print_helpers::{
    BaseCheckArgs, BaseCheckPartOutputArgs, BaseCheckPartWithOutputArgs,
};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::item_arena::ItemId;
use crate::ir::print_arena::StmtList;

impl GraphHooksCheck for Avm2Graph {
    /// Java `checkPartOutput`.
    fn check_part_output(
        &self,
        args: BaseCheckPartOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        let BaseCheckPartOutputArgs {
            graph,
            cx,
            current_ret,
            stack,
            parent: _parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop: _current_loop,
            recursion_level,
        } = args;
        self.check_part_output_hook(CheckPartOutputHookArgs {
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        })
    }

    /// Java `check`.
    fn check(
        &self,
        args: BaseCheckArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<Vec<crate::ir::Stmt>> {
        let BaseCheckArgs {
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
        } = args;
        self.check_impl(CheckImplArgs {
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
        })
    }

    /// Java `checkPartWithOutput`.
    fn check_part_with_output(
        &self,
        args: BaseCheckPartWithOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<GraphPartRef> {
        let BaseCheckPartWithOutputArgs {
            graph: _graph,
            cx,
            output,
            stack,
            local_data,
            prev,
            part,
            all_parts: _all_parts,
        } = args;
        Self::check_part_with_output_hook(cx, output, stack, local_data, prev, part)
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
        commands: &[crate::ir::Stmt],
    ) -> Option<crate::ir::ExprRef> {
        self.get_short_circuit_right_side_impl(graph, commands)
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
        self.before_get_loops_impl(graph, local_data, path, all_parts, throw_states);
    }

    /// Java `afterGetLoops`.
    fn after_get_loops(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        _all_parts: &[GraphPartRef],
    ) {
        self.after_get_loops_impl(local_data);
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
        self.get_throw_states_impl(graph, avm2_data, all_parts)
    }

    /// Java `canHandleVisited`.
    fn can_handle_visited(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        self.can_handle_visited_impl(graph, local_data, part)
    }

    /// Java `isPartReturnOnly`.
    fn is_part_return_only(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.is_part_return_only_impl(part)
    }

    /// Java `canUsePrecontinue`.
    fn can_use_precontinue(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        self.can_use_precontinue_impl(local_data, loop_)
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
        self.can_handle_loop_impl(local_data, part, loops)
    }

    /// Java `partIsSwitch`.
    fn part_is_switch(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.part_is_switch_impl(part)
    }

    /// Java `getIndependentSwitchCaseTail`.
    fn get_independent_switch_case_tail(
        &self,
        _graph: &GraphContext,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        self.get_independent_switch_case_tail_impl(cases, loops.is_empty(), throw_states.is_empty())
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, _graph: &GraphContext, part: &GraphPartRef) -> bool {
        self.is_part_empty_impl(part)
    }

    /// Java `checkPart` (null-output dispatch).
    fn check_part(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        Self::check_part_impl(graph, local_data, prev, part)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &GraphContext, all_blocks: &[GraphPartRef]) {
        self.check_graph_impl(graph, all_blocks);
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        _graph: &mut GraphContext,
        list: &mut Vec<crate::ir::Stmt>,
        last_loop_id: i64,
    ) {
        self.process_other_impl(list, last_loop_id);
    }

    /// Java `makeAllCommands`.
    fn make_all_commands(
        &self,
        graph: &GraphContext,
        commands: &mut Vec<ItemId>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_impl(graph, commands, stack);
    }

    /// Java `makeAllCommands` on IR statements.
    fn make_all_commands_stmt(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        commands: &mut Vec<crate::ir::Stmt>,
        stack: &mut TranslateStack,
    ) {
        self.make_all_commands_stmt_impl(graph, cx, commands, stack);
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
        self.make_all_branch_commands_impl(graph, cx, list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::ir::Stmt>,
    ) -> Option<crate::ir::ExprRef> {
        self.get_if_expression_impl(local_data, stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(
        &self,
        _graph: &GraphContext,
        condition: crate::ir::ExprRef,
        on_true: crate::ir::ExprRef,
        on_false: crate::ir::ExprRef,
    ) -> crate::ir::ExprRef {
        self.handle_ternar_impl(&condition, &on_true, &on_false)
    }

    /// Java `getFinalData`.
    fn get_final_data(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        _throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        self.get_final_data_impl(local_data, loops)
    }

    /// Java `backupWalkedLocalData`.
    fn backup_walked_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        self.backup_walked_impl(local_data)
    }

    /// Java `restoreWalkedLocalData`.
    fn restore_walked_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        self.restore_walked_impl(local_data, backup);
    }

    /// Java `prepareBranchLocalData`.
    fn prepare_branch_local_data(
        &self,
        _graph: &GraphContext,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    ) -> Rc<std::cell::RefCell<dyn BaseLocalData>> {
        self.prepare_branch_impl(local_data)
    }

    /// Java `canBeBreakCandidate`.
    fn can_be_break_candidate(
        &self,
        _graph: &GraphContext,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        self.can_be_break_candidate_impl(part, throw_states)
    }
}
