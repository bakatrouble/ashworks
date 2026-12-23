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

use crate::graph::graph::handle_switch::SwitchInputs;
use crate::graph::graph::print_stack_ref::PrintGraphArgs;
use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{
    StmtList, sl_extend_plain, sl_last, sl_pop, sl_snapshot, sl_take_items, stmt_list_from,
};
use crate::ir::{BinOp, Dialect, Expr, ExprKind, ExprRef, Stmt};

use super::super::action_local_data::ActionLocalData;
use super::super::swf4::ActionJump;
use super::ActionGraph;
use crate::flash::action::action_second_pass::ActionSecondPassData;
use crate::graph::graph::handle_switch::handle_switch;
use crate::graph::graph::hooks::make_all_commands_stmt;
use crate::graph::graph::print_helpers::part_is_loop_cont_bre_pre;
use crate::graph::graph::print_stack_ref::print_graph;
use crate::graph::unit_arena::must_source_rc;
use crate::ir::process_switches::fix_switch_end;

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
    switched_object: Option<ExprRef>,
    case_values: Vec<ExprRef>,
    case_body_parts: Vec<GraphPartRef>,
    set_box: Option<ExprRef>,
    second_found: bool,
}

/// Whether a statement is a store-register whose
/// value is an `§§enumerate` call (legacy
/// `StoreRegisterActionItem` over
/// `EnumerateActionItem`).
fn is_enumerate_store(stmt: &Stmt) -> bool {
    fn is_enumerate_call(expr: &ExprRef) -> bool {
        matches!(&expr.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::GetVariable { name, .. } if matches!(&name.kind, ExprKind::Lit(crate::ir::Lit::Str(text)) if text.as_ref() == "§§enumerate")))
    }
    matches!(stmt, Stmt::Expr(e) if matches!(&e.kind, ExprKind::As2Store { value: Some(v), .. } if is_enumerate_call(v)))
        || matches!(stmt, Stmt::AssignLocal { value: Some(v), .. } if matches!(&v.kind, ExprKind::As2Store { value: Some(inner), .. } if is_enumerate_call(inner)))
}

/// Store-register value of a statement, if any.
fn store_value(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => match &e.kind {
            ExprKind::As2Store { value, .. } => value.clone(),
            _ => None,
        },
        Stmt::AssignLocal { value, .. } => match value.as_ref().map(|v| &v.kind) {
            Some(ExprKind::As2Store { value: inner, .. }) => inner.clone(),
            _ => None,
        },
        _ => None,
    }
}

/// Arguments for [`check_impl`].
pub(super) struct CheckImplArgs<'a, 'b> {
    pub state: &'a ActionGraph,
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub current_ret: &'a StmtList,
    pub code: &'a Rc<dyn GraphSource>,
    pub stack: &'a mut TranslateStack,
    pub parent: Option<&'a GraphPartRef>,
    pub part: &'a GraphPartRef,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub output: &'a StmtList,
    pub current_loop: Option<&'a LoopRef>,
}

pub(super) fn check_impl(args: CheckImplArgs) -> Option<Vec<Stmt>> {
    let CheckImplArgs {
        state: _state,
        graph,
        cx,
        current_ret,
        code,
        stack,
        parent: _parent,
        part,
        stop_part,
        stop_part_kind,
        output,
        current_loop: _current_loop,
    } = args;
    let _ = current_ret;
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    let mut scan = scan_switch_head(output, part, stack, &ld.shared, &ld.state, dialect)?;
    // Second-pass switch replay (Java block).
    let current_part = replay_second_pass(cx, part, &mut scan);
    if !scan.second_found {
        if let Some(set_box) = scan.set_box {
            stack.push_ir_only(set_box);
        }
        return None;
    }
    let switched_object = scan
        .switched_object
        .take()
        .unwrap_or_else(|| Expr::new(ExprKind::Pop(None, 0)));
    let next_part = current_part.borrow().next_parts.get(1).cloned();
    let Some(next_part) = next_part else {
        if let Some(set_box) = scan.set_box {
            stack.push_ir_only(set_box);
        }
        return None;
    };
    let default_part = resolve_default_part(graph, cx, code, next_part);
    let mut items = sl_take_items(output);
    make_all_commands_stmt(graph, cx, &mut items, stack);
    sl_extend_plain(output, items);
    let (mut switch_stmt, next, ti) = handle_switch(
        graph,
        cx,
        switched_object,
        stack,
        &SwitchInputs {
            stop_part,
            stop_part_kind,
            case_values_map: &scan.case_values,
            default_part: &default_part,
            case_body_parts_in: &scan.case_body_parts,
            recursion_level: 0,
        },
    );
    // Legacy runs fixSwitchEnd a second time here (the
    // first run is inside handleSwitch).
    if let Stmt::Switch { cases, loop_id, .. } = &mut switch_stmt {
        fix_switch_end(cases, *loop_id);
    }
    let mut ret = sl_snapshot(output);
    ret.push(switch_stmt);
    if let Some(next_ref) = next {
        if let Some(ti_item) = ti {
            ret.push(ti_item);
        } else {
            let cell = stmt_list_from(ret);
            let printed = print_graph(PrintGraphArgs {
                graph,
                cx,
                stack,
                parent: None,
                part: Some(next_ref),
                stop_part: Some(stop_part.to_vec()),
                stop_part_kind: Some(stop_part_kind.to_vec()),
                ret: Some(cell.clone()),
                recursion_level: 0,
            });
            let _ = printed;
            ret = sl_take_items(&cell);
        }
    }
    Some(ret)
}

/// Validates the switch head and builds the scan state;
/// restores the popped box on validation failure.
fn scan_switch_head(
    output: &StmtList,
    part: &GraphPartRef,
    stack: &mut TranslateStack,
    shared: &SharedContext,
    state: &RenderState,
    dialect: Dialect,
) -> Option<SwitchScan> {
    if sl_last(output).is_some_and(|last| is_enumerate_store(&last)) {
        let _ = sl_pop(output);
    }
    let part_borrowed = part.borrow();
    if part_borrowed.next_parts.len() != 2 || stack.is_empty() {
        return None;
    }
    let is_strict_eq = stack.peek_ir(shared, state, dialect).is_some_and(|top| {
        matches!(
            top.kind,
            ExprKind::Binary {
                op: BinOp::StrictEq,
                ..
            }
        )
    });
    if !is_strict_eq {
        return None;
    }
    let mut scan = SwitchScan {
        switched_object: None,
        case_values: Vec::new(),
        case_body_parts: Vec::new(),
        set_box: None,
        second_found: false,
    };
    if let Some(last) = sl_last(output) {
        scan.switched_object = store_value(&last);
    }
    let set_box = stack.pop_ir(shared, state, dialect)?;
    let ExprKind::Binary {
        op: BinOp::StrictEq,
        left,
        right,
        ..
    } = &set_box.kind
    else {
        stack.push_ir_only(set_box);
        return None;
    };
    let (left, right) = (left.clone(), right.clone());
    if matches!(left.kind, ExprKind::As2Store { .. }) {
        scan.switched_object = match &left.kind {
            ExprKind::As2Store { value, .. } => value.clone().or(Some(left.clone())),
            _ => Some(left.clone()),
        };
    } else {
        scan.switched_object = Some(left);
    }
    scan.case_values.push(right);
    if scan.switched_object.is_none() {
        stack.push_ir_only(set_box);
        return None;
    }
    scan.set_box = Some(set_box);
    scan.case_body_parts
        .push(part_borrowed.next_parts[0].clone());
    Some(scan)
}

/// Second-pass switch replay; returns the current part.
fn replay_second_pass(
    cx: &PrintCx<'_>,
    part: &GraphPartRef,
    scan: &mut SwitchScan,
) -> GraphPartRef {
    let mut current_part = part.clone();
    let second_pass_data = {
        let borrowed = cx.inputs.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<ActionLocalData>()
            .and_then(|data| data.action_second_pass_data.as_ref())
            .map(ActionSecondPassData::clone_payload)
    };
    if let Some(spd) = &second_pass_data {
        for si in 0..spd.switch_parts.len() {
            let switch_parts = &spd.switch_parts[si];
            if switch_parts.is_empty() || !part_eq(&switch_parts[0], &current_part) {
                continue;
            }
            if let Some(last_part_seed) = switch_parts.last()
                && let Some(found) = find_part(last_part_seed.borrow().start, cx.inputs.all_parts)
            {
                current_part = found;
            }
            scan.case_body_parts = spd.switch_on_false_parts[si]
                .iter()
                .filter_map(|seed| find_part(seed.borrow().start, cx.inputs.all_parts))
                .collect();
            scan.case_values
                .clone_from(&spd.switch_case_expressions[si]);
            scan.second_found = true;
        }
    }
    current_part
}

/// Resolves the default part, skipping a lone jump default.
fn resolve_default_part(
    graph: &GraphContext,
    cx: &PrintCx<'_>,
    code: &Rc<dyn GraphSource>,
    next_part: GraphPartRef,
) -> GraphPartRef {
    let mut default_part = next_part;
    let skip_jump_default = default_part.borrow().start >= 0
        && default_part.borrow().start < code.size()
        && must_source_rc(code.get(default_part.borrow().start))
            .source_as_any()
            .downcast_ref::<ActionJump>()
            .is_some()
        && default_part.borrow().refs.len() == 1
        && !part_is_loop_cont_bre_pre(
            graph,
            &default_part,
            cx.output.loops,
            cx.inputs.throw_states,
        );
    let following_part = default_part.borrow().next_parts.first().cloned();
    if skip_jump_default && following_part.is_some() {
        default_part = following_part.unwrap_or_else(|| default_part.clone());
    }
    default_part
}
