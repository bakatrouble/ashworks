// SPDX-License-Identifier: LGPL-3.0-or-later
//! Strict-equals switch-chain walk of
//! `check_second_pass_switches` (split of
//! `second_pass` for the layout limit).

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::common_part::get_most_common_part;
use crate::graph::throw_state::ThrowState;
use crate::ir::{ExprKind, ExprRef, Lit, Stmt};

use super::super::action_second_pass::ActionSecondPassData;
use super::second_pass::{get_first_list_item, is_strict_switch_expr, strict_sides};

/// Read-only inputs of [`check_if_switch_chain`].
pub(super) struct CheckIfSwitchChainInputs<'a> {
    pub local_data: &'a dyn BaseLocalData,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub cond: &'a ExprRef,
    pub decision_part: Option<&'a GraphPartRef>,
    pub on_true_part: Option<&'a GraphPartRef>,
    pub on_false_part: Option<&'a GraphPartRef>,
    pub root_stmt: &'a Stmt,
}

/// Mutable outputs of [`check_if_switch_chain`].
pub(super) struct CheckIfSwitchChainOutputs<'a> {
    pub data: &'a mut ActionSecondPassData,
    pub processed_ifs: &'a mut Vec<GraphPartRef>,
}

pub(super) fn check_if_switch_chain(
    graph: &mut GraphContext,
    inputs: &CheckIfSwitchChainInputs<'_>,
    outputs: &mut CheckIfSwitchChainOutputs<'_>,
) {
    let local_data = inputs.local_data;
    let loops = inputs.loops;
    let throw_states = inputs.throw_states;
    let cond = inputs.cond;
    let decision_part = inputs.decision_part;
    let on_true_part = inputs.on_true_part;
    let on_false_part = inputs.on_false_part;
    let root_stmt = inputs.root_stmt;
    let data = &mut *outputs.data;
    let processed_ifs = &mut *outputs.processed_ifs;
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
