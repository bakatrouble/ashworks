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

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_push, cmd_take_items};
use crate::graph::graph::hooks_trait::GraphHooks;
use crate::graph::graph::hooks_trait_check::GraphHooksCheck;
use crate::graph::graph::print_state::{PrintCx, format_address};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::super::action_second_pass::ActionSecondPassContext;
use super::super::swf4::push::PushValue;
use super::super::swf4::{ActionEquals, ActionIf, ActionJump, ActionNot};
use super::super::swf5::ActionEquals2;
use super::super::swf6::ActionStrictEquals;
use super::ActionGraph;

impl GraphHooksCheck for ActionGraph {
    fn check(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        code: &Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &CmdList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        super::check_hook::check_impl(
            self,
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

    fn check_part_with_output(
        &self,
        graph: &Graph,
        output: &CmdList,
        stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        if part.borrow().start < graph.start_ip && self.is_recursive_function_entry(part) {
            let target = self.source.get(part.borrow().start);
            let label = match ActionSecondPassContext::current() {
                Some(context) => context.register_external_label(target.as_ref()),
                None => format!("addr{}", format_address(target.get_address())),
            };
            let mut items = cmd_take_items(output);
            graph.make_all_commands(&mut items, stack);
            cmd_extend_plain(output, items);
            let line_start = local_data.borrow().line_start_instruction();
            cmd_push(
                output,
                Box::new(GotoItem::new(
                    Some(ActionGraphTargetDialect::instance()),
                    Some(target),
                    line_start,
                    Some(label),
                )),
            );
            return None;
        }
        let _ = (prev, all_parts);
        graph.base_check_part_with_output(output, stack, local_data, prev, part, all_parts)
    }
}

impl GraphHooks for ActionGraph {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn before_get_loops(
        &self,
        graph: &mut Graph,
        _local_data: &Rc<RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        all_parts: &[GraphPartRef],
        _throw_states: &mut [ThrowState],
    ) {
        super::before_loops::before_get_loops_impl(self, graph, all_parts);
    }

    fn can_be_break_candidate(
        &self,
        graph: &Graph,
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
            let end_any = end_item.source_as_any();
            if end_any.downcast_ref::<ActionIf>().is_some() {
                let prev_ok = borrowed.start < borrowed.end - 1
                    && code
                        .get(borrowed.end - 1)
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
        graph: &Graph,
        commands: &[Box<dyn GraphTargetItem>],
    ) -> Option<Box<dyn GraphTargetItem>> {
        super::short_circuit::get_short_circuit_right_side_impl(self, graph, commands)
    }

    fn prepare_short_circuit_condition(
        &self,
        graph: &Graph,
        condition: Box<dyn GraphTargetItem>,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) -> Box<dyn GraphTargetItem> {
        super::short_circuit::prepare_short_circuit_condition_impl(
            self, graph, condition, output, stack,
        )
    }

    fn make_all_commands(
        &self,
        graph: &Graph,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        super::make_commands::make_all_commands_impl(self, graph, commands, stack);
    }

    fn final_process_stack(
        &self,
        graph: &mut Graph,
        _stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _path: Option<&str>,
    ) {
        self.set_frame_loaded_scope(output.iter().map(|item| item.clone_box()).collect());
        let _ = graph;
    }

    fn has_shared_operand_stack(&self, _graph: &Graph) -> bool {
        *self.shares_operand_stack.borrow()
    }

    fn supports_labeled_breaks_and_continues(&self, _graph: &Graph) -> bool {
        false
    }

    fn check_ip(&self, graph: &Graph, ip: i32) -> i32 {
        let _ = graph;
        let code = &self.source;
        let code_size = code.size();
        if ip >= code_size {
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
        graph: &mut Graph,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        list: &[Box<dyn GraphTargetItem>],
    ) -> Option<SecondPassData> {
        super::second_pass::prepare_second_pass_impl(
            self,
            graph,
            local_data,
            loops,
            throw_states,
            list,
        )
    }

    fn final_process(
        &self,
        graph: &mut Graph,
        parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        super::final_process::final_process_impl(
            self, graph, parent, list, level, local_data, path,
        );
    }

    fn final_process_after(
        &self,
        graph: &mut Graph,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        super::final_process::final_process_after_impl(self, graph, list, level, local_data, path);
    }

    fn get_sub_graphs(&self, _graph: &Graph) -> Vec<(String, Graph)> {
        self.build_sub_graphs()
    }
}

/// One `checkIp` pass (Java body without the
/// recursion wrapper).
fn check_ip_once(
    code: &super::super::action_graph_source::ActionGraphSource,
    ip: i32,
) -> Option<i32> {
    use crate::graph::graph_source::GraphSource as _;
    let code_size = code.size();
    let action = code.get(ip);
    let any = action.source_as_any();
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
    let equals_any = equals_item.source_as_any();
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
    let _ = code.get(nip).source_as_any().downcast_ref::<ActionNot>()?;
    nip += 1;
    nip = ip_after_jumps(code, nip);
    if nip >= code_size {
        return None;
    }
    let if_target = code
        .get(nip)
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
    use crate::graph::graph_source::GraphSource as _;
    while nip < code.size() {
        let Some(jump) = code
            .get(nip)
            .source_as_any()
            .downcast_ref::<ActionJump>()
            .cloned()
        else {
            break;
        };
        let nip2 = code.adr2pos(jump.get_target_address());
        if nip2 == nip {
            break;
        }
        nip = nip2;
    }
    nip
}
