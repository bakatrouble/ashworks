// SPDX-License-Identifier: LGPL-3.0-or-later
//! Always-break loop helpers of
//! `detect_always_break_loops` (split for the
//! layout limit).

use std::rc::Rc;

use crate::graph::graph_part::reachability::LeadsToInputs;
use crate::graph::loops::loop_local_data::LoopLocalDataInputs;

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;
use crate::graph::graph_source::GraphSource;
use crate::graph::loops::loop_local_data::LoopLocalData;
use crate::graph::print::print_state::{PrintCx, PrintState};

/// Back-edge key set by (from, to) part keys.
type EdgeKeySet = std::collections::HashSet<((i32, i32), (i32, i32)), FastBuildHasher>;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph_part::reachability::{get_reachable_parts, leads_to};
use crate::graph::hooks::graph_hooks_base::create_translate_stack;
use crate::graph::hooks::graph_hooks_base::is_terminal_exit_part;
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list, sl_push};
use crate::graph::ir::{Expr, ExprKind, Lit, Stmt};
use crate::graph::loop_::Loop;
use crate::graph::loops::handle_loop::handle_loop;
use crate::graph::reachability::closure_plumbing::closure_reachable_bits;
use crate::graph::reachability::reachability_cache::GraphPartBitSet;
use crate::graph::reachability::reachability_plumbing::get_reachability_part_index;
use crate::graph::reachability::reachable_parts::get_common_part;
use crate::graph::stop_part_kind::StopPartKind;

/// Loop key sets of [`detect_always_break_loops`].
pub(super) fn detect_break_key_sets(
    cx: &PrintCx<'_>,
) -> (
    std::collections::HashSet<(i32, i32), FastBuildHasher>,
    EdgeKeySet,
) {
    let mut ig: std::collections::HashSet<(i32, i32), FastBuildHasher> = fast_hash_set();
    let mut back_edges: EdgeKeySet = fast_hash_set();
    for el in cx.output.loops.iter() {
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
    (ig, back_edges)
}

/// Reachability/ignore guard for one ref of
/// [`detect_always_break_loops`].
pub(super) fn detect_break_ref_ok(
    graph: &mut GraphContext,
    part_reachable: Option<&GraphPartBitSet>,
    r: &GraphPartRef,
    part: &GraphPartRef,
    ig: &std::collections::HashSet<(i32, i32), FastBuildHasher>,
    visited: &std::collections::HashSet<(i32, i32), FastBuildHasher>,
) -> bool {
    let reachable_index = get_reachability_part_index(graph, r);
    if !crate::helpers::expect_some(part_reachable, "just computed").get(reachable_index) {
        return false;
    }
    if Rc::ptr_eq(r, part) {
        return false;
    }
    if ig.contains(&part_key(r)) {
        return false;
    }
    if visited.contains(&part_key(r)) {
        return false;
    }
    true
}

/// Reachable-bits computation of
/// [`detect_always_break_loops`].
pub(super) fn detect_break_reachable(
    graph: &mut GraphContext,
    cx: &PrintCx<'_>,
    part: &GraphPartRef,
    code: &dyn GraphSource,
) -> GraphPartBitSet {
    // Transitive closure when available; identical bit
    // set to the `getReachableParts` walk below.
    closure_reachable_bits(
        graph,
        &*cx.inputs.local_data.borrow(),
        part,
        cx.output.loops.as_slice(),
        &*cx.inputs.throw_states,
        true,
    )
    .unwrap_or_else(|| {
        get_reachable_parts(
            &*cx.inputs.local_data.borrow(),
            graph,
            code,
            part,
            cx.output.loops.as_slice(),
            &*cx.inputs.throw_states,
            true,
        )
    })
}

/// Arguments for [`detect_break_resolve_common`].
#[derive(Clone, Copy)]
pub(super) struct DetectBreakCommonInputs<'a, 'b> {
    pub(super) cx: &'a PrintCx<'b>,
    pub(super) code: &'a dyn GraphSource,
    pub(super) r: &'a GraphPartRef,
    pub(super) next_part: &'a GraphPartRef,
    pub(super) n: &'a GraphPartRef,
    pub(super) ig: &'a std::collections::HashSet<(i32, i32), FastBuildHasher>,
    pub(super) shared_exit: Option<&'a GraphPartRef>,
}

/// Common-part resolution of [`detect_always_break_loops`].
pub(super) fn detect_break_resolve_common(
    graph: &mut GraphContext,
    args: DetectBreakCommonInputs,
) -> Option<GraphPartRef> {
    let mut n2 = get_common_part(
        graph,
        &*args.cx.inputs.local_data.borrow(),
        Some(args.r),
        &[args.next_part.clone(), args.n.clone()],
        args.cx.output.loops.as_slice(),
        &*args.cx.inputs.throw_states,
    );
    let second_pass_goto_target = args
        .cx
        .inputs
        .local_data
        .borrow()
        .second_pass_data()
        .is_some_and(|second| {
            second
                .goto_target_ips
                .contains(&args.next_part.borrow().start)
        });
    if n2.is_none()
        && !args.ig.contains(&part_key(args.next_part))
        && !args.ig.contains(&part_key(args.n))
        && second_pass_goto_target
        && is_terminal_exit_part(
            graph,
            &*args.cx.inputs.local_data.borrow(),
            args.n,
            &*args.cx.inputs.throw_states,
        )
    {
        n2 = Some(args.next_part.clone());
    }
    if n2.is_none()
        && let Some(shared) = args.shared_exit
        && !args.ig.contains(&part_key(shared))
        && leads_to(LeadsToInputs {
            local_data: &*args.cx.inputs.local_data.borrow(),
            gr: graph,
            code: args.code,
            from: args.n,
            part: shared,
            loops: args.cx.output.loops.as_slice(),
            throw_states: &*args.cx.inputs.throw_states,
            first_can_be_loop_continue: true,
        })
    {
        n2 = Some(shared.clone());
    }
    n2
}

/// Read-only inputs of [`detect_break_create_loop`].
pub(super) struct BreakCreateInputs<'a> {
    pub(super) part: &'a GraphPartRef,
    pub(super) next_part: &'a GraphPartRef,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) code: &'a dyn GraphSource,
    pub(super) n2: Option<GraphPartRef>,
    pub(super) recursion_level: i32,
}

/// Mutable outputs of [`detect_break_create_loop`].
pub(super) struct BreakCreateOutputs<'a> {
    pub(super) current_ret: &'a mut StmtList,
    pub(super) ret_local: &'a mut StmtList,
    pub(super) ig: &'a mut std::collections::HashSet<(i32, i32), FastBuildHasher>,
    pub(super) part_reachable: &'a mut Option<GraphPartBitSet>,
    pub(super) stack: &'a mut Vec<GraphPartRef>,
    pub(super) visited: &'a mut std::collections::HashSet<(i32, i32), FastBuildHasher>,
}

/// Loop creation of [`detect_always_break_loops`];
/// `true` restarts the walk.
pub(super) fn detect_break_create_loop(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    inputs: &BreakCreateInputs<'_>,
    outputs: &mut BreakCreateOutputs<'_>,
) -> bool {
    let part = inputs.part;
    let next_part = inputs.next_part;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let code = inputs.code;
    let n2 = inputs.n2.clone();
    let recursion_level = inputs.recursion_level;
    let current_ret = &mut *outputs.current_ret;
    let ret_local = &mut *outputs.ret_local;
    let ig = &mut *outputs.ig;
    let part_reachable = &mut *outputs.part_reachable;
    let stack = &mut *outputs.stack;
    let visited = &mut *outputs.visited;
    let Some(n2_part) = n2 else {
        return false;
    };
    if n2_part.borrow().start >= code.size() {
        return false;
    }
    let el = Loop::new(
        i64::try_from(cx.output.loops.len()).unwrap_or(i64::MAX),
        Some(part.clone()),
        Some(n2_part.clone()),
    );
    el.borrow_mut().phase = 1;
    cx.output.loops.push(el.clone());
    *part_reachable = None;
    ig.insert(part_key(&n2_part));
    let commands = empty_stmt_list();
    let new_loop_stmt = Stmt::UniversalLoop {
        cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
        body: Vec::new(),
        label: None,
        loop_id: el.borrow().id,
        line: 0,
    };
    sl_push(current_ret, new_loop_stmt.clone());
    if let Some(current) = &state.current_loop {
        let loop_data = LoopLocalData::new(
            state.precontinue_commands.clone(),
            stop_part.to_vec(),
            stop_part_kind.to_vec(),
            ret_local.clone(),
            state.s_pre_loop.clone(),
            &LoopLocalDataInputs {
                part: None,
                is_loop: state.is_loop,
                loop_item: state.loop_item.clone(),
                commands: current_ret.clone(),
                li: state.li.clone(),
                current_loop: Some(current.clone()),
                loop_type_found: state.loop_type_found,
                do_while_candidate: state.do_while_candidate,
            },
        );
        handle_loop(graph, cx, loop_data, recursion_level);
        current.borrow_mut().phase = 1;
    }
    state.loop_item = Some(new_loop_stmt.clone());
    state.li = Some(new_loop_stmt);
    state.loop_type_found = true;
    state.do_while_candidate = false;
    state.precontinue_commands = empty_stmt_list();
    state.s_pre_loop = Some(create_translate_stack(graph, cx.inputs.path));
    state.current_loop = Some(el);
    ret_local.clone_from(current_ret);
    *current_ret = commands;
    state.is_loop = true;
    if !ig.contains(&part_key(next_part)) {
        stack.clear();
        stack.push(next_part.clone());
        visited.clear();
        return true;
    }
    false
}
