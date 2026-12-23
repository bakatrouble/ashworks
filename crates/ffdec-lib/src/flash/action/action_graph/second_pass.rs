// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.prepareSecondPass` +
//! `checkSecondPassSwitches` (Java): collects
//! strict-equals switch chains from the first-pass
//! tree (with the DoWhile→UniversalLoop rewrite for
//! detection) into `ActionSecondPassData`.
//! Step-7 flip onto IR statements (If parts ride on
//! `Stmt::If`).

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_loop::invert_cond;
use crate::graph::graph::print_state::is_block_stmt;
use crate::graph::graph_part::{GraphPart, GraphPartRef};
use crate::graph::loop_::LoopRef;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::throw_state::ThrowState;
use crate::ir::ops::BinOp;
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

use super::super::action_second_pass::ActionSecondPassData;
use super::ActionGraph;
use super::second_pass_chain::{
    CheckIfSwitchChainInputs, CheckIfSwitchChainOutputs, check_if_switch_chain,
};

/// Java `prepareSecondPass`.
pub(super) fn prepare_second_pass_impl(
    state: &ActionGraph,
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Stmt],
) -> SecondPassData {
    let mut data = ActionSecondPassData::new();
    let mut processed: Vec<GraphPartRef> = Vec::new();
    check_second_pass_switches(
        graph,
        local_data,
        loops,
        throw_states,
        list,
        &mut data,
        &mut processed,
    );
    state.stash_prepared_second_pass(data.clone_payload());
    data.base
}

pub(super) fn get_first_list_item(list: &[Stmt]) -> Option<Stmt> {
    for item in list {
        if matches!(item, Stmt::Label(_)) {
            continue;
        }
        return Some(item.clone());
    }
    None
}

fn check_second_pass_switches(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Stmt],
    data: &mut ActionSecondPassData,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    // Detection clone with DoWhile rewrites (Java
    // mutates the live list; see module doc).
    let mut detection: Vec<Stmt> = list.to_vec();
    for index in 0..detection.len() {
        let is_do_while = matches!(detection[index], Stmt::DoWhile { .. });
        if !is_do_while {
            continue;
        }
        let mut dw = detection.remove(index);
        let Stmt::DoWhile {
            body: mut commands,
            cond: mut expression,
            loop_id,
            ..
        } = std::mem::replace(
            &mut dw,
            Stmt::DoWhile {
                body: Vec::new(),
                cond: Vec::new(),
                label: None,
                line: 0,
                loop_id: 0,
            },
        )
        else {
            detection.insert(index, dw);
            continue;
        };
        let Some(expr) = expression.pop() else {
            detection.insert(
                index,
                Stmt::DoWhile {
                    body: commands,
                    cond: expression,
                    label: None,
                    line: 0,
                    loop_id,
                },
            );
            continue;
        };
        commands.extend(expression.into_iter().map(Stmt::Expr));
        let inverted = invert_cond(&expr);
        let mut if_stmt = Stmt::If {
            cond: inverted,
            then_: vec![Stmt::Break {
                label: None,
                script_end_return: false,
                loop_id,
            }],
            els: Vec::new(),
            decision_part: Some(GraphPart::new(
                i32::MAX,
                i32::try_from(processed_ifs.len()).unwrap_or(i32::MAX),
            )),
            on_true_part: None,
            on_false_part: None,
        };
        let _ = &mut if_stmt;
        commands.push(if_stmt);
        let universal = Stmt::UniversalLoop {
            cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
            body: commands,
            label: None,
            loop_id,
            line: 0,
        };
        detection.insert(index, universal);
    }
    check_switches_in_list(
        graph,
        local_data,
        loops,
        throw_states,
        &detection,
        data,
        processed_ifs,
    );
}

fn check_switches_in_list(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Stmt],
    data: &mut ActionSecondPassData,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    for item in list {
        if let Stmt::If {
            cond,
            decision_part,
            on_true_part,
            on_false_part,
            ..
        } = item
        {
            check_if_switch_chain(
                graph,
                &CheckIfSwitchChainInputs {
                    local_data,
                    loops,
                    throw_states,
                    cond,
                    decision_part: decision_part.as_ref(),
                    on_true_part: on_true_part.as_ref(),
                    on_false_part: on_false_part.as_ref(),
                    root_stmt: item,
                },
                &mut CheckIfSwitchChainOutputs {
                    data,
                    processed_ifs,
                },
            );
        }
        if is_block_stmt(item) {
            for sub in item.subs() {
                check_switches_in_list(
                    graph,
                    local_data,
                    loops,
                    throw_states,
                    sub,
                    data,
                    processed_ifs,
                );
            }
        }
    }
}

/// Some(is_neq) for strict switch expressions.
pub(super) fn is_strict_switch_expr(expr: &ExprRef) -> Option<bool> {
    match &expr.kind {
        ExprKind::Binary {
            op: BinOp::StrictNeq,
            ..
        } => Some(true),
        ExprKind::Binary {
            op: BinOp::StrictEq,
            ..
        } => Some(false),
        _ => None,
    }
}

pub(super) fn strict_sides(expr: &ExprRef) -> Option<(ExprRef, ExprRef)> {
    match &expr.kind {
        ExprKind::Binary {
            op: BinOp::StrictEq | BinOp::StrictNeq,
            left,
            right,
            ..
        } => Some((left.clone(), right.clone())),
        _ => None,
    }
}
