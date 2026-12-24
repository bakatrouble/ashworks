// SPDX-License-Identifier: LGPL-3.0-or-later
//! `GraphHooks` implementation for `ActionGraph`
//! (Java `ActionGraph` overrides): before-loops
//! recursive-function detection, break candidates,
//! short-circuit right sides, make-all-commands
//! temporary-register promotion, shared operand
//! stack, legacy short-circuit preparation and
//! `checkIp`. `finalProcess`/`finalProcessAfter`
//! live in `final_process`/`for_in`; the switch
//! `check` hook lives in `check_hook`.

use crate::action::action_graph::check_hook::CheckImplInputs;
use ffdec_graph::hooks::graph_hooks_base::{BaseCheckInputs, BaseCheckPartWithOutputInputs};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use ffdec_graph::GraphContext;
use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::graph_source::GraphSource;
use ffdec_graph::hooks::hooks_trait::GraphHooks;
use ffdec_graph::hooks::hooks_trait_check::GraphHooksCheck;
use ffdec_graph::loop_::LoopRef;
use ffdec_graph::print::print_state::{PrintCx, format_address};
use ffdec_graph::second_pass_data::SecondPassData;
use ffdec_graph::throw_state::ThrowState;
use ffdec_graph::translate_stack::TranslateStack;

use super::super::action_second_pass::ActionSecondPassContext;
use super::super::swf4::push::PushValue;
use super::super::swf4::{ActionEquals, ActionIf, ActionJump, ActionNot};
use super::super::swf5::ActionEquals2;
use super::super::swf6::ActionStrictEquals;
use super::ActionGraph;
use ffdec_graph::hooks::graph_hooks_base::base_check_part_with_output;
use ffdec_graph::hooks::loop_hooks::make_all_commands_stmt;
use ffdec_graph::ir::print_arena::sl_extend_plain;
use ffdec_graph::ir::print_arena::sl_push;
use ffdec_graph::ir::print_arena::sl_take_items;
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::unit_arena::must_source_rc;

impl GraphHooksCheck for ActionGraph {
    fn check(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckInputs<'_>,
    ) -> Option<Vec<ffdec_graph::ir::Stmt>> {
        super::check_hook::run_action_check(
            graph,
            cx,
            stack,
            &CheckImplInputs {
                current_ret: inputs.current_ret,
                code: inputs.code,
                part: inputs.part,
                stop_part: inputs.stop_part,
                stop_part_kind: inputs.stop_part_kind,
                output: inputs.output,
            },
        )
    }

    fn check_part_with_output(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckPartWithOutputInputs<'_>,
    ) -> Option<GraphPartRef> {
        let output = inputs.output;
        let prev = inputs.prev;
        let part = inputs.part;
        let all_parts = inputs.all_parts;
        if part.borrow().start < graph.start_ip && self.is_recursive_function_entry(part) {
            let target = self.source.get(part.borrow().start);
            let label = match ActionSecondPassContext::current() {
                Some(context) => context.register_external_label(target),
                None => format!("addr{}", format_address(target.get_address())),
            };
            let mut items = sl_take_items(output);
            make_all_commands_stmt(graph, cx, &mut items, stack);
            sl_extend_plain(output, items);
            sl_push(
                output,
                ffdec_graph::ir::Stmt::Goto {
                    label: Some(Rc::from(label.as_str())),
                    body: None,
                },
            );
            return None;
        }
        let _ = (prev, all_parts);
        base_check_part_with_output(graph, cx, stack, inputs)
    }
}

impl GraphHooks for ActionGraph {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn before_get_loops(
        &self,
        graph: &mut GraphContext,
        _local_data: &Rc<RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        all_parts: &[GraphPartRef],
        _throw_states: &mut [ThrowState],
    ) {
        super::before_loops::before_get_loops_avm2(self, graph, all_parts);
    }

    fn can_be_break_candidate(
        &self,
        graph: &GraphContext,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        _throw_states: &[ThrowState],
    ) -> bool {
        let code = &self.source;
        let refs_count = part.borrow().refs.len();
        if refs_count <= 1 {
            return true;
        }
        let mut is_switch = true;
        for reference in &part.borrow().refs.clone() {
            let borrowed = reference.borrow();
            let end_item = code.get(borrowed.end);
            let end_rc = must_source_rc(end_item);
            let end_any = end_rc.source_as_any();
            if end_any.downcast_ref::<ActionIf>().is_some() {
                let prev_ok = borrowed.start < borrowed.end - 1
                    && must_source_rc(code.get(borrowed.end - 1))
                        .source_as_any()
                        .downcast_ref::<ActionStrictEquals>()
                        .is_some();
                if !prev_ok {
                    is_switch = false;
                }
            } else {
                is_switch = false;
            }
        }
        let _ = graph;
        !is_switch
    }

    fn get_short_circuit_right_side(
        &self,
        graph: &GraphContext,
        commands: &[ffdec_graph::ir::Stmt],
    ) -> Option<ffdec_graph::ir::ExprRef> {
        super::short_circuit::get_short_circuit_right_side_avm2(self, graph, commands)
    }

    fn prepare_short_circuit_condition(
        &self,
        graph: &GraphContext,
        condition: ffdec_graph::ir::ExprRef,
        output: &mut Vec<ffdec_graph::ir::Stmt>,
        stack: &mut TranslateStack,
    ) -> ffdec_graph::ir::ExprRef {
        super::short_circuit::prepare_short_circuit_condition(self, graph, condition, output, stack)
    }

    fn make_all_commands(
        &self,
        graph: &GraphContext,
        commands: &mut Vec<ItemId>,
        stack: &mut TranslateStack,
    ) {
        super::make_commands::make_all_commands_avm2(self, graph, commands, stack);
    }

    fn make_all_commands_stmt(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        commands: &mut Vec<ffdec_graph::ir::Stmt>,
        stack: &mut TranslateStack,
    ) {
        super::make_commands::make_all_commands_stmt_avm2(self, graph, cx, commands, stack);
    }

    fn final_process_stack(
        &self,
        graph: &mut GraphContext,
        _stack: &mut TranslateStack,
        output: &mut Vec<ffdec_graph::ir::Stmt>,
        _path: Option<&str>,
    ) {
        self.set_frame_loaded_scope(output.clone());
        let _ = graph;
    }

    fn has_shared_operand_stack(&self, _graph: &GraphContext) -> bool {
        *self.shares_operand_stack.borrow()
    }

    fn supports_labeled_breaks_and_continues(&self, _graph: &GraphContext) -> bool {
        false
    }

    fn check_ip(&self, graph: &GraphContext, ip: i32) -> i32 {
        let _ = graph;
        let code = &self.source;
        let code_size = code.size();
        if ip < 0 || ip >= code_size {
            return ip;
        }
        let mut current = ip;
        loop {
            let old = current;
            if let Some(nip) = check_ip_once(code, current) {
                current = nip;
            }
            if current == old || current >= code_size {
                return current;
            }
        }
    }

    fn prepare_second_pass(
        &self,
        graph: &mut GraphContext,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        list: &[ffdec_graph::ir::Stmt],
    ) -> Option<SecondPassData> {
        Some(super::second_pass::prepare_second_pass(
            self,
            graph,
            local_data,
            loops,
            throw_states,
            list,
        ))
    }

    fn get_sub_graphs(&self, _graph: &GraphContext) -> Vec<(String, GraphContext)> {
        self.build_sub_graphs()
    }
}

/// One `checkIp` pass (Java body without the
/// recursion wrapper).
fn check_ip_once(
    code: &super::super::action_graph_source::ActionGraphSource,
    ip: i32,
) -> Option<i32> {
    use ffdec_graph::graph_source::GraphSource as _;
    let code_size = code.size();
    let action = code.get(ip);
    let action_rc = must_source_rc(action);
    let any = action_rc.source_as_any();
    let push = any.downcast_ref::<super::super::swf4::push::ActionPush>()?;
    if push.values.len() != 1 || !matches!(push.values[0], PushValue::Null) {
        return None;
    }
    let mut nip = ip;
    if nip + 1 >= code_size {
        return None;
    }
    nip += 1;
    nip = ip_after_jumps(code, nip);
    if nip >= code_size {
        return None;
    }
    let equals_item = code.get(nip);
    let equals_rc = must_source_rc(equals_item);
    let equals_any = equals_rc.source_as_any();
    let is_equals = equals_any.downcast_ref::<ActionEquals>().is_some()
        || equals_any.downcast_ref::<ActionEquals2>().is_some();
    if !is_equals {
        return None;
    }
    nip += 1;
    nip = ip_after_jumps(code, nip);
    if nip >= code_size {
        return None;
    }
    let _ = must_source_rc(code.get(nip))
        .source_as_any()
        .downcast_ref::<ActionNot>()?;
    nip += 1;
    nip = ip_after_jumps(code, nip);
    if nip >= code_size {
        return None;
    }
    let if_target = must_source_rc(code.get(nip))
        .source_as_any()
        .downcast_ref::<ActionIf>()?
        .get_target_address();
    let mut jip = code.adr2pos(if_target);
    jip = ip_after_jumps(code, jip);
    if jip == ip { Some(nip + 1) } else { None }
}

fn ip_after_jumps(
    code: &super::super::action_graph_source::ActionGraphSource,
    mut nip: i32,
) -> i32 {
    use ffdec_graph::graph_source::GraphSource as _;
    if nip < 0 {
        return code.size();
    }
    while nip < code.size() {
        let Some(jump) = must_source_rc(code.get(nip))
            .source_as_any()
            .downcast_ref::<ActionJump>()
            .cloned()
        else {
            break;
        };
        let nip2 = code.adr2pos(jump.get_target_address());
        if nip2 < 0 {
            return code.size();
        }
        if nip2 == nip {
            break;
        }
        nip = nip2;
    }
    nip
}
