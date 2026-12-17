// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple `AVM2Graph` hook overrides:
//! `canResolvePopsAfterExitIfs`,
//! `getShortCircuitRightSide`, `canBeBreakCandidate`.

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_code::declarations::is_unbounded_type;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;

impl GraphHooksCheck for Avm2Graph {
    /// Java `checkPartOutput` (delegates to
    /// `checkTry`).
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
        let Some(detection) = self.check_try_detect(
            graph,
            cx,
            current_ret,
            stack,
            part,
            stop_part,
            stop_part_kind,
            recursion_level,
        ) else {
            return false;
        };
        self.check_try_catch(
            graph,
            cx,
            current_ret,
            stack,
            stop_part,
            stop_part_kind,
            recursion_level,
            detection,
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
        let borrowed = local_data.borrow();
        let data = borrowed
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>()?;
        self.check_part_with_output_impl(Some(output), stack, data, prev, part)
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
        if commands.len() == 3
            && commands[0].as_any().downcast_ref::<PopItem>().is_some()
            && commands[2].as_any().downcast_ref::<PushItem>().is_some()
            && let Some(assignment) = commands[1].as_any().downcast_ref::<SetLocalAvm2Item>()
            && let Some(assigned_ref) = assignment.get_value()
        {
            let assignment = assignment.clone();
            let assigned = assigned_ref.clone_box();
            let mut result = commands[2]
                .base()
                .value
                .as_ref()
                .map_or_else(|| commands[2].clone_box(), |value| value.clone_box());
            while result.as_any().downcast_ref::<CoerceAvm2Item>().is_some()
                && is_unbounded_type(result.return_type().as_ref())
            {
                result = result
                    .base()
                    .value
                    .as_ref()
                    .map_or_else(|| result.clone_box(), |value| value.clone_box());
            }
            if assignment.compound_operator.is_none()
                && assigned.is_compile_time()
                && result.is_compile_time()
                && !assigned.has_side_effect()
                && !result.has_side_effect()
            {
                let assigned_value = assigned.get_result();
                let result_value = result.get_result();
                if same_result_value(assigned_value.as_ref(), result_value.as_ref()) {
                    // A compiler temporary can leave the
                    // assigned constant on the stack
                    // instead of duplicating the
                    // assignment itself.
                    return Some(Box::new(assignment));
                }
            }
        }
        graph.base_get_short_circuit_right_side(commands)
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
        let mut borrowed = local_data.borrow_mut();
        if let Some(avm2_data) = borrowed
            .as_any_mut()
            .downcast_mut::<crate::flash::abc::avm2_local_data::Avm2LocalData>(
        ) {
            avm2_data.in_get_loops = false;
        }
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

    /// Java `checkPart` (delegates to
    /// `checkPartWithOutput` with null output; stack
    /// mutations are output-guarded upstream, so a
    /// scratch stack is faithful).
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

    /// Java `canBeBreakCandidate`: parts targeted by
    /// a throw state cannot be break candidates.
    fn can_be_break_candidate(
        &self,
        _graph: &Graph,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        for throw_state in throw_states {
            if let Some(target) = &throw_state.target_part
                && crate::graph::graph_part::part_eq(target, part)
            {
                return false;
            }
        }
        true
    }
}

/// Java `sameValue` comparison: numeric results
/// compare by `Double.doubleToLongBits` (NaN
/// canonicalized, signed zero distinguished);
/// other results compare by equality.
fn same_result_value(left: Option<&EcmaValue>, right: Option<&EcmaValue>) -> bool {
    match (left, right) {
        (Some(EcmaValue::Number(a)), Some(EcmaValue::Number(b))) => {
            java_double_bits(*a) == java_double_bits(*b)
        }
        _ => left == right,
    }
}

fn java_double_bits(value: f64) -> u64 {
    if value.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        value.to_bits()
    }
}
