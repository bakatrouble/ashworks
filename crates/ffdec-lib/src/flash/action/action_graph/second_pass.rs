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
use crate::graph::graph_part::{GraphPart, GraphPartRef, part_eq};
use crate::graph::loop_::LoopRef;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::throw_state::ThrowState;
use crate::ir::ops::BinOp;
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

use super::super::action_second_pass::ActionSecondPassData;
use super::ActionGraph;
use crate::graph::graph::common_part::get_most_common_part;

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

fn get_first_list_item(list: &[Stmt]) -> Option<Stmt> {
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
            check_if_switch_chain(CheckIfSwitchChainArgs {
                graph,
                local_data,
                loops,
                throw_states,
                cond,
                decision_part: decision_part.as_ref(),
                on_true_part: on_true_part.as_ref(),
                on_false_part: on_false_part.as_ref(),
                root_stmt: item,
                data,
                processed_ifs,
            });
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
fn is_strict_switch_expr(expr: &ExprRef) -> Option<bool> {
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

fn strict_sides(expr: &ExprRef) -> Option<(ExprRef, ExprRef)> {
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

/// Arguments for [`check_if_switch_chain`].
struct CheckIfSwitchChainArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11> {
    pub graph: &'a1 mut GraphContext,
    pub local_data: &'a2 dyn BaseLocalData,
    pub loops: &'a3 [LoopRef],
    pub throw_states: &'a4 [ThrowState],
    pub cond: &'a5 ExprRef,
    pub decision_part: Option<&'a6 GraphPartRef>,
    pub on_true_part: Option<&'a7 GraphPartRef>,
    pub on_false_part: Option<&'a8 GraphPartRef>,
    pub root_stmt: &'a9 Stmt,
    pub data: &'a10 mut ActionSecondPassData,
    pub processed_ifs: &'a11 mut Vec<GraphPartRef>,
}

fn check_if_switch_chain(args: CheckIfSwitchChainArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>) {
    let CheckIfSwitchChainArgs {
        graph,
        local_data,
        loops,
        throw_states,
        cond,
        decision_part,
        on_true_part,
        on_false_part,
        root_stmt,
        data,
        processed_ifs,
    } = args;
    let Some(first_decision) = decision_part.cloned() else {
        return;
    };
    if processed_ifs
        .iter()
        .any(|processed| part_eq(processed, &first_decision))
    {
        return;
    }
    let Some(is_neq) = is_strict_switch_expr(cond) else {
        return;
    };
    let Some((first_left, first_right)) = strict_sides(cond) else {
        return;
    };
    // Register identity by store-register name (the
    // IR store keeps the printed register name; reads
    // of the same register carry the same name).
    let (reg_name, svar): (Option<String>, Option<ExprRef>) = match &first_left.kind {
        ExprKind::As2Store { name, .. } => (Some(name.to_string()), None),
        _ => (None, Some(first_left.clone())),
    };
    let first_case = if is_neq {
        on_true_part.cloned()
    } else {
        on_false_part.cloned()
    };
    let mut walk = SwitchChainWalk {
        is_neq,
        switch_parts: vec![first_decision.clone()],
        switch_expressions: vec![first_right],
        switch_on_false: vec![on_true_part.cloned()],
        switch_cases: vec![first_case],
    };
    walk_switch_chain(
        &mut walk,
        reg_name.as_ref(),
        svar.as_ref(),
        root_stmt,
        processed_ifs,
    );
    let SwitchChainWalk {
        switch_parts,
        switch_expressions,
        switch_on_false,
        switch_cases,
        ..
    } = walk;
    if switch_parts.len() > 1 {
        let cases_present: Vec<GraphPartRef> = switch_cases.iter().flatten().cloned().collect();
        data.switch_parts.push(switch_parts);
        data.switch_on_false_parts
            .push(switch_on_false.into_iter().flatten().collect());
        data.switch_case_expressions.push(switch_expressions);
        data.base.switch_cases.push(cases_present.clone());
        if let Some(common) =
            get_most_common_part(graph, local_data, &cases_present, loops, throw_states, &[])
        {
            data.base.switch_breaks.push(common);
        }
    }
}

/// Accumulator state of [`check_if_switch_chain`]'s
/// chain walk.
struct SwitchChainWalk {
    is_neq: bool,
    switch_parts: Vec<GraphPartRef>,
    switch_expressions: Vec<ExprRef>,
    switch_on_false: Vec<Option<GraphPartRef>>,
    switch_cases: Vec<Option<GraphPartRef>>,
}

/// Chain-walk phase of [`check_if_switch_chain`]:
/// follows nested strict-switch ifs, collecting
/// parts, expressions, and cases.
fn walk_switch_chain(
    walk: &mut SwitchChainWalk,
    reg_name: Option<&String>,
    svar: Option<&ExprRef>,
    root_stmt: &Stmt,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    let mut current_stmt: Stmt = root_stmt.clone();
    while let Stmt::If {
        then_,
        els,
        decision_part: current_decision,
        on_true_part: _current_true_part,
        on_false_part: _current_false_part,
        ..
    } = &current_stmt
    {
        let branch_list: &[Stmt] = if walk.is_neq { then_ } else { els };
        let Some(first) = get_first_list_item(branch_list) else {
            break;
        };
        let Stmt::If {
            cond: next_cond,
            decision_part: next_decision,
            on_true_part: next_true_part,
            on_false_part: next_false_part,
            ..
        } = &first
        else {
            break;
        };
        let Some(next_is_neq) = is_strict_switch_expr(next_cond) else {
            break;
        };
        let Some((left, right)) = strict_sides(next_cond) else {
            break;
        };
        walk.is_neq = next_is_neq;
        let matched = if let Some(reg_name) = reg_name {
            match &left.kind {
                ExprKind::GetVariable { name, .. } => match &name.kind {
                    ExprKind::Lit(Lit::Str(text)) => text.as_ref() == reg_name.as_str(),
                    _ => false,
                },
                _ => false,
            }
        } else if let Some(svar_box) = svar {
            &left == svar_box
        } else {
            false
        };
        if !matched {
            break;
        }
        if let Some(decision) = current_decision {
            processed_ifs.push(decision.clone());
        }
        if let Some(next_decision_part) = next_decision {
            processed_ifs.push(next_decision_part.clone());
            walk.switch_parts.push(next_decision_part.clone());
        }
        walk.switch_on_false.push(next_true_part.clone());
        walk.switch_expressions.push(right);
        walk.switch_cases.push(if walk.is_neq {
            next_true_part.clone()
        } else {
            next_false_part.clone()
        });
        current_stmt = first.clone();
    }
}
