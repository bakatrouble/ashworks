// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.check` hook: strict-equals switch
//! detection over the operand stack (Java `check`
//! override; the second-pass switch replay and the
//! `handleSwitch` dispatch).
//!
//! Documented deviations: Java's `if (false)` inner
//! switch-scan block is dead upstream and omitted;
//! second-pass part lookups that miss keep the
//! current part / drop the case (Java would deref
//! null); the recursion level passed to
//! `handleSwitch` is 0 (the port bundles it in the
//! print context and the ported body ignores it).

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{
    CmdList, cmd_extend_plain, cmd_last, cmd_list_from, cmd_pop, cmd_snapshot, cmd_take_items,
};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::super::action_local_data::ActionLocalData;
use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::operations::StrictEqActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::swf4::ActionJump;
use super::ActionGraph;

/// Finds a part containing an IP (Java `findPart`).
fn find_part(ip: i32, all_parts: &[GraphPartRef]) -> Option<GraphPartRef> {
    all_parts
        .iter()
        .find(|part| part.borrow().contains_ip(ip))
        .cloned()
}

/// Accumulation of the switch-detection state (Java
/// locals in `check`).
struct SwitchScan {
    switched_object: Option<Box<dyn GraphTargetItem>>,
    case_values: Vec<Box<dyn GraphTargetItem>>,
    case_body_parts: Vec<GraphPartRef>,
    set_box: Option<Box<dyn GraphTargetItem>>,
    second_found: bool,
}

#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java check hook signature (PrintCx-bundled)"
)]
#[allow(clippy::too_many_lines, reason = "Java check hook ported as written")]
pub(super) fn check_impl(
    _state: &ActionGraph,
    graph: &mut Graph,
    cx: &mut PrintCx<'_>,
    current_ret: &CmdList,
    code: &Rc<dyn GraphSource>,
    stack: &mut TranslateStack,
    _parent: Option<&GraphPartRef>,
    part: &GraphPartRef,
    stop_part: &[GraphPartRef],
    stop_part_kind: &[StopPartKind],
    output: &CmdList,
    _current_loop: Option<&LoopRef>,
) -> Option<Vec<Box<dyn GraphTargetItem>>> {
    let _ = current_ret;
    if let Some(last) = cmd_last(output)
        && let Some(store) = last.as_any().downcast_ref::<StoreRegisterActionItem>()
        && store
            .value()
            .as_any()
            .downcast_ref::<EnumerateActionItem>()
            .is_some()
    {
        let _ = cmd_pop(output);
    }
    let part_borrowed = part.borrow();
    if part_borrowed.next_parts.len() != 2 || stack.is_empty() {
        return None;
    }
    let is_strict_eq = stack
        .peek_ref()
        .is_some_and(|top| top.as_any().downcast_ref::<StrictEqActionItem>().is_some());
    if !is_strict_eq {
        return None;
    }
    let switch_start_item = code.get(part_borrowed.start);
    let mut scan = SwitchScan {
        switched_object: None,
        case_values: Vec::new(),
        case_body_parts: Vec::new(),
        set_box: None,
        second_found: false,
    };
    if let Some(last) = cmd_last(output)
        && let Some(store) = last.as_any().downcast_ref::<StoreRegisterActionItem>()
    {
        scan.switched_object = Some(store.value().clone_box());
    }
    let set_box = stack.pop()?;
    let Some(set) = set_box.as_any().downcast_ref::<StrictEqActionItem>() else {
        stack.push(set_box);
        return None;
    };
    let (left, right) = {
        let base = set.binary_base();
        (base.left_side.clone_box(), base.right_side.clone_box())
    };
    if let Some(store) = left.as_any().downcast_ref::<StoreRegisterActionItem>() {
        scan.switched_object = Some(store.value().clone_box());
    } else {
        scan.switched_object = Some(left);
    }
    scan.case_values.push(right);
    if scan.switched_object.is_none() {
        stack.push(set_box);
        return None;
    }
    scan.set_box = Some(set_box);
    scan.case_body_parts
        .push(part_borrowed.next_parts[0].clone());
    drop(part_borrowed);

    // Second-pass switch replay (Java block).
    let mut current_part = part.clone();
    let second_pass_data = {
        let borrowed = cx.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<ActionLocalData>()
            .and_then(|data| data.action_second_pass_data.as_ref())
            .map(crate::flash::action::action_second_pass::ActionSecondPassData::clone_payload)
    };
    if let Some(spd) = &second_pass_data {
        for si in 0..spd.switch_parts.len() {
            let switch_parts = &spd.switch_parts[si];
            if switch_parts.is_empty() || !part_eq(&switch_parts[0], &current_part) {
                continue;
            }
            if let Some(last_part_seed) = switch_parts.last()
                && let Some(found) = find_part(last_part_seed.borrow().start, cx.all_parts)
            {
                current_part = found;
            }
            scan.case_body_parts = spd.switch_on_false_parts[si]
                .iter()
                .filter_map(|seed| find_part(seed.borrow().start, cx.all_parts))
                .collect();
            scan.case_values = spd.switch_case_expressions[si]
                .iter()
                .map(|item| item.clone_box())
                .collect();
            scan.second_found = true;
        }
    }

    if !scan.second_found {
        if let Some(set_box) = scan.set_box {
            stack.push(set_box);
        }
        return None;
    }
    let switched_object = scan.switched_object.take().unwrap_or_else(|| {
        Box::new(crate::graph::model::pop_item::PopItem::fresh_for_stack())
            as Box<dyn GraphTargetItem>
    });
    let next_part = current_part.borrow().next_parts.get(1).cloned();
    let Some(next_part) = next_part else {
        if let Some(set_box) = scan.set_box {
            stack.push(set_box);
        }
        return None;
    };
    let mut default_part = next_part.clone();
    let skip_jump_default = default_part.borrow().start >= 0
        && default_part.borrow().start < code.size()
        && code
            .get(default_part.borrow().start)
            .source_as_any()
            .downcast_ref::<ActionJump>()
            .is_some()
        && default_part.borrow().refs.len() == 1
        && !graph.part_is_loop_cont_bre_pre(&default_part, cx.loops, cx.throw_states);
    let following_part = default_part.borrow().next_parts.first().cloned();
    if skip_jump_default && following_part.is_some() {
        default_part = following_part.unwrap_or_else(|| default_part.clone());
    }
    let mut items = cmd_take_items(output);
    graph.make_all_commands(&mut items, stack);
    cmd_extend_plain(output, items);
    let (mut switch_item, next, ti) = graph.handle_switch(
        cx,
        switched_object,
        Some(switch_start_item),
        stack,
        stop_part,
        stop_part_kind,
        &scan.case_values,
        &default_part,
        &scan.case_body_parts,
        0,
    );
    graph.fix_switch_end(&mut switch_item);
    let mut ret = cmd_snapshot(output);
    ret.push(Box::new(switch_item));
    if let Some(next_ref) = next {
        if let Some(ti_item) = ti {
            ret.push(ti_item);
        } else {
            let cell = cmd_list_from(ret);
            let printed = graph.print_graph(
                cx,
                stack,
                None,
                Some(next_ref),
                Some(stop_part.to_vec()),
                Some(stop_part_kind.to_vec()),
                Some(cell.clone()),
                0,
            );
            let _ = printed;
            ret = cmd_take_items(&cell);
        }
    }
    Some(ret)
}
