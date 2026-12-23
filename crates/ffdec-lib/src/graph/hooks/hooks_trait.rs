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

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::hooks::hooks_trait_check::GraphHooksCheck;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::item_arena::ItemId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_state::PrintCx;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use crate::graph::base_restore_walked_local_data;
use crate::graph::finalize::final_process::base_final_process_stack;
use crate::graph::hooks::graph_hooks_base::base_can_handle_loop;
use crate::graph::hooks::graph_hooks_base::base_can_handle_visited;
use crate::graph::hooks::graph_hooks_base::base_can_use_precontinue;
use crate::graph::hooks::graph_hooks_base::base_get_if_expression;
use crate::graph::hooks::graph_hooks_base::base_get_short_circuit_right_side;
use crate::graph::hooks::graph_hooks_base::base_has_shared_operand_stack;
use crate::graph::hooks::graph_hooks_base::base_is_part_return_only;
use crate::graph::hooks::graph_hooks_base::base_prepare_short_circuit_condition;
use crate::graph::hooks::loop_hooks::base_can_be_break_candidate;
use crate::graph::hooks::loop_hooks::base_part_is_switch;
use crate::graph::print::print_branches::base_make_all_branch_commands_cmd;
use crate::graph::print::print_if_branch::base_handle_ternar;
use crate::graph::structure::translate::base_after_get_loops;
use crate::graph::structure::translate::base_before_get_loops;
use crate::graph::structure::translate::base_get_final_data;
use crate::graph::structure::translate::base_get_throw_states;
use crate::graph::structure::translate::base_is_part_empty;
use crate::graph::structure::translate::base_prepare_second_pass;
use crate::graph::switches::handle_switch::base_get_independent_switch_case_tail;
use crate::graph::switches::process_switches::base_process_other;
use crate::graph::switches::process_switches::base_supports_labeled_breaks_and_continues;
use crate::graph::{
    base_backup_walked_local_data, base_check_graph, base_check_ip, base_check_part,
};
use crate::graph::{base_get_next_parts, base_get_sub_graphs, base_make_all_commands};
use crate::graph::{base_make_all_commands_stmt, base_prepare_branch_local_data};

/// Overridable `Graph` hooks (Java protected methods
/// overridden by subclasses such as `AVM2Graph`).
pub trait GraphHooks: GraphHooksCheck {
    /// Concrete type as `Any` (supports Java downcasts
    /// of the hooks object, e.g. `ActionGraph`).
    fn as_any(&self) -> &dyn Any;

    /// Java `getShortCircuitRightSide`.
    fn get_short_circuit_right_side(
        &self,
        graph: &GraphContext,
        commands: &[crate::graph::ir::Stmt],
    ) -> Option<crate::graph::ir::ExprRef> {
        base_get_short_circuit_right_side(graph, commands)
    }

    /// Java `canBeBreakCandidate`.
    fn can_be_break_candidate(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        base_can_be_break_candidate(graph, local_data, part, throw_states)
    }

    /// Java `beforeGetLoops`. The local-data cell is
    /// passed (not a shared borrow) because the AVM2
    /// override mutates `AVM2LocalData` fields through
    /// it, as Java does through the aliased reference.
    fn before_get_loops(
        &self,
        graph: &mut GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        base_before_get_loops(graph, &*local_data.borrow(), path, all_parts, throw_states);
    }

    /// Java `afterGetLoops`.
    fn after_get_loops(
        &self,
        graph: &GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        path: Option<&str>,
        all_parts: &[GraphPartRef],
    ) {
        base_after_get_loops(graph, &*local_data.borrow(), path, all_parts);
    }

    /// Java `canHandleVisited`.
    fn can_handle_visited(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        base_can_handle_visited(graph, local_data, part)
    }

    /// Java `isPartReturnOnly`.
    fn is_part_return_only(&self, graph: &GraphContext, part: &GraphPartRef) -> bool {
        base_is_part_return_only(graph, part)
    }

    /// Java `canUsePrecontinue`.
    fn can_use_precontinue(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        base_can_use_precontinue(graph, local_data, loop_)
    }

    /// Java `canHandleLoop`.
    fn can_handle_loop(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> bool {
        base_can_handle_loop(graph, local_data, part, loops, throw_states)
    }

    /// Java `getNextParts`.
    fn get_next_parts(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Vec<GraphPartRef> {
        base_get_next_parts(graph, local_data, part)
    }

    /// Java `checkPart`.
    fn check_part(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        base_check_part(graph, local_data, prev, part)
    }

    /// Java `isPartEmpty`.
    fn is_part_empty(&self, graph: &GraphContext, part: &GraphPartRef) -> bool {
        base_is_part_empty(graph, part)
    }

    /// Java `processOther`.
    fn process_other(
        &self,
        graph: &mut GraphContext,
        list: &mut Vec<crate::graph::ir::Stmt>,
        last_loop_id: i64,
    ) {
        base_process_other(graph, list, last_loop_id);
    }

    /// Java `getFinalData`.
    fn get_final_data(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        base_get_final_data(graph, local_data, loops, throw_states)
    }

    /// Java `backupWalkedLocalData`.
    fn backup_walked_local_data(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn Any>> {
        base_backup_walked_local_data(graph, local_data)
    }

    /// Java `restoreWalkedLocalData` (cell because the
    /// AVM2 override mutates the parsed-exception lists
    /// in place, like Java's shared lists).
    fn restore_walked_local_data(
        &self,
        graph: &GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        backup: Option<Box<dyn Any>>,
    ) {
        base_restore_walked_local_data(graph, local_data, backup);
    }

    /// Java `prepareBranchLocalData`.
    fn prepare_branch_local_data(
        &self,
        graph: &GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
    ) -> Rc<RefCell<dyn BaseLocalData>> {
        base_prepare_branch_local_data(graph, local_data)
    }

    /// Java `partIsSwitch`.
    fn part_is_switch(&self, graph: &GraphContext, part: &GraphPartRef) -> bool {
        base_part_is_switch(graph, part)
    }

    /// Java `getIndependentSwitchCaseTail`.
    fn get_independent_switch_case_tail(
        &self,
        graph: &GraphContext,
        cases: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        base_get_independent_switch_case_tail(graph, cases, loops, throw_states)
    }

    /// Java `getThrowStates`. Takes the mutable graph
    /// and the local-data cell because the AVM2
    /// override computes code stats and splits parts
    /// (Java mutates both through aliased references).
    fn get_throw_states(
        &self,
        graph: &mut GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        base_get_throw_states(graph, &*local_data.borrow(), all_parts)
    }
    /// Java `makeAllCommands`.
    fn make_all_commands(
        &self,
        graph: &GraphContext,
        commands: &mut Vec<ItemId>,
        stack: &mut TranslateStack,
    ) {
        base_make_all_commands(graph, commands, stack);
    }

    /// Java `makeAllCommands` on IR statements (step-7
    /// flip; the legacy `make_all_commands` remains for
    /// the AS2 source sink until it flips).
    fn make_all_commands_stmt(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        commands: &mut Vec<crate::graph::ir::Stmt>,
        stack: &mut TranslateStack,
    ) {
        base_make_all_commands_stmt(graph, cx, commands, stack);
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
        base_make_all_branch_commands_cmd(graph, cx, list, stack, branches_leave_values);
    }

    /// Java `getIfExpression`.
    fn get_if_expression(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::graph::ir::Stmt>,
    ) -> Option<crate::graph::ir::ExprRef> {
        base_get_if_expression(graph, local_data, stack, output)
    }

    /// Java `handleTernar`.
    fn handle_ternar(
        &self,
        graph: &GraphContext,
        condition: crate::graph::ir::ExprRef,
        on_true: crate::graph::ir::ExprRef,
        on_false: crate::graph::ir::ExprRef,
    ) -> crate::graph::ir::ExprRef {
        base_handle_ternar(graph, &condition, on_true, on_false)
    }

    /// Java `checkGraph`.
    fn check_graph(&self, graph: &GraphContext, all_blocks: &[GraphPartRef]) {
        base_check_graph(graph, all_blocks);
    }

    /// Java `prepareShortCircuitCondition`.
    fn prepare_short_circuit_condition(
        &self,
        graph: &GraphContext,
        condition: crate::graph::ir::ExprRef,
        output: &mut Vec<crate::graph::ir::Stmt>,
        stack: &mut TranslateStack,
    ) -> crate::graph::ir::ExprRef {
        base_prepare_short_circuit_condition(graph, condition, output, stack)
    }

    /// Java `hasSharedOperandStack`.
    fn has_shared_operand_stack(&self, graph: &GraphContext) -> bool {
        base_has_shared_operand_stack(graph)
    }

    /// Java `supportsLabeledBreaksAndContinues`.
    fn supports_labeled_breaks_and_continues(&self, graph: &GraphContext) -> bool {
        base_supports_labeled_breaks_and_continues(graph)
    }

    /// Java `checkIp`.
    fn check_ip(&self, graph: &GraphContext, ip: i32) -> i32 {
        base_check_ip(graph, ip)
    }

    /// Java `prepareSecondPass`.
    fn prepare_second_pass(
        &self,
        graph: &mut GraphContext,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        list: &[crate::graph::ir::Stmt],
    ) -> Option<SecondPassData> {
        base_prepare_second_pass(graph, local_data, loops, throw_states, list)
    }

    /// Java `finalProcessStack`.
    fn final_process_stack(
        &self,
        graph: &mut GraphContext,
        stack: &mut TranslateStack,
        output: &mut Vec<crate::graph::ir::Stmt>,
        path: Option<&str>,
    ) {
        base_final_process_stack(graph, stack, output, path);
    }

    /// Java `getSubGraphs`.
    fn get_sub_graphs(&self, graph: &GraphContext) -> Vec<(String, GraphContext)> {
        base_get_sub_graphs(graph)
    }
}
