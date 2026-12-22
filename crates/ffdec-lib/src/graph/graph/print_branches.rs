// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch dispatch of `printGraph` (split of `Graph.java`):
//! switch (>2 next parts / switch part) vs. two-way branch
//! selection, plus always-break loop recovery used by the
//! two-way section (see `print_if_branch.rs`).

use crate::graph::graph::loop_local_data::LoopLocalDataArgs;
use crate::graph::graph::print_if_branch::HandleIfBranchArgs;
use crate::graph::graph::print_switch_branch::HandleSwitchBranchArgs;
use crate::graph::graph_part::reachability::LeadsToArgs;
use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;

/// Back-edge key set by (from, to) part keys.
type EdgeKeySet = std::collections::HashSet<((i32, i32), (i32, i32)), FastBuildHasher>;
use super::closure_plumbing::closure_reachable_bits;
use super::handle_loop::handle_loop;
use super::hooks::part_is_switch;
use super::hooks_dispatch::get_next_parts;
use super::print_helpers::create_translate_stack;
use super::print_helpers::is_terminal_exit_part;
use super::print_if_branch::handle_if_branch;
use super::print_stmt_connected::make_all_commands_cmd;
use super::print_switch_branch::handle_switch_branch;
use super::reachability::get_common_part;
use super::reachability_plumbing::get_reachability_part_index;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph::reachability_cache::PartBitSet;
use crate::graph::graph_part::reachability::{get_reachable_parts, leads_to};
use crate::graph::loop_::Loop;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_push, stmt_list_new};
use crate::ir::{Expr, ExprKind, Lit, Stmt};

pub fn base_make_all_branch_commands_cmd(
    graph: &GraphContext,
    cx: &mut PrintCx<'_>,
    list: &StmtList,
    stack: &mut TranslateStack,
    _branches_leave_values: bool,
) {
    make_all_commands_cmd(graph, cx, list, stack);
}

/// Arguments for [`handle_part_branches`].
pub struct HandlePartBranchesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub stack: &'a5 mut TranslateStack,
    pub part: &'a6 GraphPartRef,
    pub parent: &'a7 Option<GraphPartRef>,
    pub stop_part: &'a8 mut [GraphPartRef],
    pub stop_part_kind: &'a9 mut [StopPartKind],
    pub current_ret: &'a10 mut StmtList,
    pub ret_local: &'a11 mut StmtList,
    pub expression_stack_join: &'a12 mut Option<GraphPartRef>,
    pub recursion_level: i32,
}

pub fn handle_part_branches(
    args: HandlePartBranchesArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) {
    let HandlePartBranchesArgs {
        graph,
        cx,
        state,
        stack,
        part,
        parent: _parent,
        stop_part,
        stop_part_kind,
        current_ret,
        ret_local,
        expression_stack_join,
        recursion_level,
    } = args;
    let next_parts = get_next_parts(graph, &*cx.local_data.borrow(), part);
    if next_parts.len() > 2 || part_is_switch(graph, part) {
        handle_switch_branch(HandleSwitchBranchArgs {
            graph,
            cx,
            state,
            stack,
            part,
            next_parts: &next_parts,
            stop_part,
            stop_part_kind,
            current_ret,
            ret_local,
            recursion_level,
        });
    }
    if state.next_one_part.is_none() && next_parts.len() == 2 && !part_is_switch(graph, part) {
        handle_if_branch(HandleIfBranchArgs {
            graph,
            cx,
            state,
            stack,
            part,
            stop_part,
            stop_part_kind,
            current_ret,
            ret_local,
            expression_stack_join,
            recursion_level,
        });
    }
}

/// Arguments for [`detect_always_break_loops`].
pub struct DetectAlwaysBreakLoopsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12>
{
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub part: &'a5 GraphPartRef,
    pub nps: &'a6 [GraphPartRef],
    pub next: &'a7 mut Option<GraphPartRef>,
    pub shared_exit: &'a8 Option<GraphPartRef>,
    pub current_ret: &'a9 mut StmtList,
    pub ret_local: &'a10 mut StmtList,
    pub stop_part: &'a11 [GraphPartRef],
    pub stop_part_kind: &'a12 [StopPartKind],
    pub recursion_level: i32,
}

#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn detect_always_break_loops(
    args: DetectAlwaysBreakLoopsArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) {
    let DetectAlwaysBreakLoopsArgs {
        graph,
        cx,
        state,
        part,
        nps,
        next,
        shared_exit,
        current_ret,
        ret_local,
        stop_part,
        stop_part_kind,
        recursion_level,
    } = args;
    let Some(code) = graph.code.clone() else {
        return;
    };
    let Some(next_part) = next.clone() else {
        return;
    };
    // Membership by part key (`part_eq` semantics):
    // linear Vec scans here are quadratic over the
    // walked region on branch-heavy bodies.
    let mut ig: std::collections::HashSet<(i32, i32), FastBuildHasher> = fast_hash_set();
    let mut back_edges: EdgeKeySet = fast_hash_set();
    for el in cx.loops.iter() {
        let borrowed = el.borrow();
        if let Some(cont) = &borrowed.loop_continue {
            for be in &borrowed.back_edges {
                back_edges.insert((part_key(be), part_key(cont)));
            }
        }
        if borrowed.phase == 1 {
            if let Some(cont) = &borrowed.loop_continue {
                ig.insert(part_key(cont));
            }
            if let Some(brk) = &borrowed.loop_break {
                ig.insert(part_key(brk));
            }
        }
    }

    let mut stack: Vec<GraphPartRef> = vec![next_part.clone()];
    let mut visited: std::collections::HashSet<(i32, i32), FastBuildHasher> = fast_hash_set();
    let mut part_reachable: Option<PartBitSet> = None;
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
                // Transitive closure when available
                //; identical bit set to the
                // `getReachableParts` walk below.
                part_reachable = Some(
                    closure_reachable_bits(
                        graph,
                        &*cx.local_data.borrow(),
                        part,
                        cx.loops.as_slice(),
                        &*cx.throw_states,
                        true,
                    )
                    .unwrap_or_else(|| {
                        get_reachable_parts(
                            &*cx.local_data.borrow(),
                            graph,
                            code.as_ref(),
                            part,
                            cx.loops.as_slice(),
                            &*cx.throw_states,
                            true,
                        )
                    }),
                );
            }
            let reachable_index = get_reachability_part_index(graph, r);
            if !crate::helpers::expect_some(part_reachable.as_ref(), "just computed")
                .get(reachable_index)
            {
                continue;
            }
            if Rc::ptr_eq(r, part) {
                continue;
            }
            if ig.contains(&part_key(r)) {
                continue;
            }
            if visited.contains(&part_key(r)) {
                continue;
            }
            let r_nexts = get_next_parts(graph, &*cx.local_data.borrow(), r);
            for n in &r_nexts {
                if visited.contains(&part_key(n)) {
                    continue;
                }
                if !leads_to(LeadsToArgs {
                    local_data: &*cx.local_data.borrow(),
                    gr: graph,
                    code: code.as_ref(),
                    from: n,
                    part: &next_part,
                    loops: cx.loops.as_slice(),
                    throw_states: &*cx.throw_states,
                    first_can_be_loop_continue: true,
                }) {
                    let mut n2 = get_common_part(
                        graph,
                        &*cx.local_data.borrow(),
                        Some(r),
                        &[next_part.clone(), n.clone()],
                        cx.loops.as_slice(),
                        &*cx.throw_states,
                    );
                    let second_pass_goto_target = cx
                        .local_data
                        .borrow()
                        .second_pass_data()
                        .is_some_and(|second| {
                            second.goto_target_ips.contains(&next_part.borrow().start)
                        });
                    if n2.is_none()
                        && !ig.contains(&part_key(&next_part))
                        && !ig.contains(&part_key(n))
                        && second_pass_goto_target
                        && is_terminal_exit_part(
                            graph,
                            &*cx.local_data.borrow(),
                            n,
                            &*cx.throw_states,
                        )
                    {
                        n2 = Some(next_part.clone());
                    }
                    if n2.is_none()
                        && let Some(shared) = shared_exit
                        && !ig.contains(&part_key(shared))
                        && leads_to(LeadsToArgs {
                            local_data: &*cx.local_data.borrow(),
                            gr: graph,
                            code: code.as_ref(),
                            from: n,
                            part: shared,
                            loops: cx.loops.as_slice(),
                            throw_states: &*cx.throw_states,
                            first_can_be_loop_continue: true,
                        })
                    {
                        n2 = Some(shared.clone());
                    }
                    if let Some(n2_part) = n2
                        && n2_part.borrow().start < code.size()
                    {
                        let el = Loop::new(
                            i64::try_from(cx.loops.len()).unwrap_or(i64::MAX),
                            Some(part.clone()),
                            Some(n2_part.clone()),
                        );
                        el.borrow_mut().phase = 1;
                        cx.loops.push(el.clone());
                        part_reachable = None;
                        ig.insert(part_key(&n2_part));
                        let commands = stmt_list_new();
                        let new_loop_stmt = Stmt::UniversalLoop {
                            cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
                            body: Vec::new(),
                            label: None,
                            loop_id: el.borrow().id,
                            line: 0,
                        };
                        sl_push(current_ret, new_loop_stmt.clone());
                        if let Some(current) = &state.current_loop {
                            let loop_data = LoopLocalData::new(LoopLocalDataArgs {
                                part: None,
                                is_loop: state.is_loop,
                                loop_item: state.loop_item.clone(),
                                commands: current_ret.clone(),
                                li: state.li.clone(),
                                current_loop: Some(current.clone()),
                                loop_type_found: state.loop_type_found,
                                do_while_candidate: state.do_while_candidate,
                                precontinue_commands: state.precontinue_commands.clone(),
                                stop_part: stop_part.to_vec(),
                                stop_part_kind: stop_part_kind.to_vec(),
                                ret: ret_local.clone(),
                                s_pre_loop: state.s_pre_loop.clone(),
                            });
                            handle_loop(graph, cx, loop_data, recursion_level);
                            current.borrow_mut().phase = 1;
                        }
                        state.loop_item = Some(new_loop_stmt.clone());
                        state.li = Some(new_loop_stmt);
                        state.loop_type_found = true;
                        state.do_while_candidate = false;
                        state.precontinue_commands = stmt_list_new();
                        state.s_pre_loop = Some(create_translate_stack(graph, cx.path));
                        state.current_loop = Some(el);
                        ret_local.clone_from(current_ret);
                        *current_ret = commands;
                        state.is_loop = true;
                        if !ig.contains(&part_key(&next_part)) {
                            stack.clear();
                            stack.push(next_part.clone());
                            visited.clear();
                            continue 'loops;
                        }
                    }
                }
            }
            stack.push(r.clone());
        }
    }
    let _ = nps;
}
