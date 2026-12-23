// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch dispatch of `printGraph` (split of `Graph.java`):
//! switch (>2 next parts / switch part) vs. two-way branch
//! selection, plus always-break loop recovery used by the
//! two-way section (see `print_if_branch.rs`).

use crate::graph::graph_part::reachability::LeadsToInputs;
use crate::graph::print::print_if_branch::{HandleIfBranchInputs, HandleIfBranchOutputs};
use crate::graph::print::print_switch_branch::{
    HandleSwitchBranchInputs, HandleSwitchBranchOutputs,
};
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;
use crate::graph::print::print_state::{PrintCx, PrintState};

use super::print_branches_detect::{
    BreakCreateInputs, BreakCreateOutputs, DetectBreakCommonInputs, detect_break_create_loop,
    detect_break_key_sets, detect_break_reachable, detect_break_ref_ok,
    detect_break_resolve_common,
};

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::hooks::hooks_dispatch::get_next_parts;
use crate::graph::hooks::loop_hooks::part_is_switch;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::print::print_if_branch::handle_if_branch;
use crate::graph::print::print_stmt_connected::make_all_commands_cmd;
use crate::graph::print::print_switch_branch::handle_switch_branch;
use crate::graph::reachability::reachability_cache::GraphPartBitSet;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

pub fn base_make_all_branch_commands_cmd(
    graph: &GraphContext,
    cx: &mut PrintCx<'_>,
    list: &StmtList,
    stack: &mut TranslateStack,
    _branches_leave_values: bool,
) {
    make_all_commands_cmd(graph, cx, list, stack);
}

/// Read-only inputs of [`handle_part_branches`].
pub struct GraphPartBranchInputs<'a> {
    pub part: &'a GraphPartRef,
    pub recursion_level: i32,
}

/// Mutable outputs of [`handle_part_branches`].
pub struct GraphPartBranchOutputs<'a> {
    pub stop_part: &'a mut [GraphPartRef],
    pub stop_part_kind: &'a mut [StopPartKind],
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
}

pub fn handle_part_branches(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    inputs: &GraphPartBranchInputs<'_>,
    outputs: &mut GraphPartBranchOutputs<'_>,
) {
    let part = inputs.part;
    let recursion_level = inputs.recursion_level;
    let stop_part = &mut *outputs.stop_part;
    let stop_part_kind = &mut *outputs.stop_part_kind;
    let current_ret = &mut *outputs.current_ret;
    let ret_local = &mut *outputs.ret_local;
    let expression_stack_join = &mut *outputs.expression_stack_join;
    let next_parts = get_next_parts(graph, &*cx.inputs.local_data.borrow(), part);
    if next_parts.len() > 2 || part_is_switch(graph, part) {
        handle_switch_branch(
            graph,
            cx,
            state,
            stack,
            &HandleSwitchBranchInputs {
                next_parts: &next_parts,
                current_ret,
                recursion_level,
            },
            &mut HandleSwitchBranchOutputs {
                stop_part,
                stop_part_kind,
                ret_local,
            },
        );
    }
    if state.next_one_part.is_none() && next_parts.len() == 2 && !part_is_switch(graph, part) {
        handle_if_branch(
            graph,
            cx,
            state,
            stack,
            &HandleIfBranchInputs {
                part,
                stop_part,
                stop_part_kind,
                recursion_level,
            },
            &mut HandleIfBranchOutputs {
                current_ret,
                ret_local,
                expression_stack_join,
            },
        );
    }
}

/// Read-only inputs of [`detect_always_break_loops`].
pub struct AlwaysBreakInputs<'a> {
    pub part: &'a GraphPartRef,
    pub nps: &'a [GraphPartRef],
    pub shared_exit: &'a Option<GraphPartRef>,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub recursion_level: i32,
}

/// Mutable outputs of [`detect_always_break_loops`].
pub struct AlwaysBreakOutputs<'a> {
    pub next: &'a mut Option<GraphPartRef>,
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
}

pub fn detect_always_break_loops(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    inputs: &AlwaysBreakInputs<'_>,
    outputs: &mut AlwaysBreakOutputs<'_>,
) {
    let part = inputs.part;
    let nps = inputs.nps;
    let shared_exit = inputs.shared_exit;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let recursion_level = inputs.recursion_level;
    let next = &mut *outputs.next;
    let current_ret = &mut *outputs.current_ret;
    let ret_local = &mut *outputs.ret_local;
    let Some(code) = graph.code.clone() else {
        return;
    };
    let Some(next_part) = next.clone() else {
        return;
    };
    // Membership by part key (`part_eq` semantics):
    // linear Vec scans here are quadratic over the
    // walked region on branch-heavy bodies.
    let (mut ig, back_edges) = detect_break_key_sets(cx);

    let mut stack: Vec<GraphPartRef> = vec![next_part.clone()];
    let mut visited: std::collections::HashSet<(i32, i32), FastBuildHasher> = fast_hash_set();
    let mut part_reachable: Option<GraphPartBitSet> = None;
    'loops: while let Some(p) = stack.pop() {
        visited.insert(part_key(&p));
        if Rc::ptr_eq(&p, part) {
            continue;
        }
        let refs = p.borrow().refs.clone();
        for r in &refs {
            if back_edges.contains(&(part_key(r), part_key(&p))) {
                continue;
            }
            if part_reachable.is_none() {
                part_reachable = Some(detect_break_reachable(graph, cx, part, code.as_ref()));
            }
            if !detect_break_ref_ok(graph, part_reachable.as_ref(), r, part, &ig, &visited) {
                continue;
            }
            let r_nexts = get_next_parts(graph, &*cx.inputs.local_data.borrow(), r);
            for n in &r_nexts {
                if visited.contains(&part_key(n)) {
                    continue;
                }
                if !leads_to(LeadsToInputs {
                    local_data: &*cx.inputs.local_data.borrow(),
                    gr: graph,
                    code: code.as_ref(),
                    from: n,
                    part: &next_part,
                    loops: cx.output.loops.as_slice(),
                    throw_states: &*cx.inputs.throw_states,
                    first_can_be_loop_continue: true,
                }) {
                    let n2 = detect_break_resolve_common(
                        &mut *graph,
                        DetectBreakCommonInputs {
                            cx: &*cx,
                            code: code.as_ref(),
                            r,
                            next_part: &next_part,
                            n,
                            ig: &ig,
                            shared_exit: shared_exit.as_ref(),
                        },
                    );
                    if detect_break_create_loop(
                        &mut *graph,
                        &mut *cx,
                        &mut *state,
                        &BreakCreateInputs {
                            part,
                            next_part: &next_part,
                            stop_part,
                            stop_part_kind,
                            code: code.as_ref(),
                            n2,
                            recursion_level,
                        },
                        &mut BreakCreateOutputs {
                            current_ret: &mut *current_ret,
                            ret_local: &mut *ret_local,
                            ig: &mut ig,
                            part_reachable: &mut part_reachable,
                            stack: &mut stack,
                            visited: &mut visited,
                        },
                    ) {
                        continue 'loops;
                    }
                }
            }
            stack.push(r.clone());
        }
    }
    let _ = nps;
}
