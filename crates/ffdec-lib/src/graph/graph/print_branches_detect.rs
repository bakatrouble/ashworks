// SPDX-License-Identifier: LGPL-3.0-or-later
//! Always-break loop helpers of
//! `detect_always_break_loops` (split for the
//! layout limit).

use std::rc::Rc;

use crate::graph::graph::loop_local_data::LoopLocalDataArgs;
use crate::graph::graph_part::reachability::LeadsToArgs;

use crate::graph::graph::GraphContext;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;
use crate::graph::graph_source::GraphSource;

/// Back-edge key set by (from, to) part keys.
type EdgeKeySet = std::collections::HashSet<((i32, i32), (i32, i32)), FastBuildHasher>;
use super::closure_plumbing::closure_reachable_bits;
use super::handle_loop::handle_loop;
use super::print_helpers::create_translate_stack;
use super::print_helpers::is_terminal_exit_part;
use super::reachability::get_common_part;
use super::reachability_plumbing::get_reachability_part_index;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph::reachability_cache::PartBitSet;
use crate::graph::graph_part::reachability::{get_reachable_parts, leads_to};
use crate::graph::loop_::Loop;
use crate::graph::stop_part_kind::StopPartKind;
use crate::ir::print_arena::{StmtList, sl_push, stmt_list_new};
use crate::ir::{Expr, ExprKind, Lit, Stmt};

/// Loop key sets of [`detect_always_break_loops`].
pub(super) fn detect_break_key_sets(
    cx: &PrintCx<'_>,
) -> (
    std::collections::HashSet<(i32, i32), FastBuildHasher>,
    EdgeKeySet,
) {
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
    (ig, back_edges)
}

/// Reachability/ignore guard for one ref of
/// [`detect_always_break_loops`].
pub(super) fn detect_break_ref_ok(
    graph: &mut GraphContext,
    part_reachable: Option<&PartBitSet>,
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
) -> PartBitSet {
    // Transitive closure when available; identical bit
    // set to the `getReachableParts` walk below.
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
            code,
            part,
            cx.loops.as_slice(),
            &*cx.throw_states,
            true,
        )
    })
}

/// Arguments for [`detect_break_resolve_common`].
#[derive(Clone, Copy)]
pub(super) struct DetectBreakCommonArgs<'c, 'x, 'p> {
    pub(super) cx: &'c PrintCx<'x>,
    pub(super) code: &'p dyn GraphSource,
    pub(super) r: &'p GraphPartRef,
    pub(super) next_part: &'p GraphPartRef,
    pub(super) n: &'p GraphPartRef,
    pub(super) ig: &'p std::collections::HashSet<(i32, i32), FastBuildHasher>,
    pub(super) shared_exit: Option<&'p GraphPartRef>,
}

/// Common-part resolution of [`detect_always_break_loops`].
pub(super) fn detect_break_resolve_common(
    graph: &mut GraphContext,
    args: DetectBreakCommonArgs<'_, '_, '_>,
) -> Option<GraphPartRef> {
    let mut n2 = get_common_part(
        graph,
        &*args.cx.local_data.borrow(),
        Some(args.r),
        &[args.next_part.clone(), args.n.clone()],
        args.cx.loops.as_slice(),
        &*args.cx.throw_states,
    );
    let second_pass_goto_target =
        args.cx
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
            &*args.cx.local_data.borrow(),
            args.n,
            &*args.cx.throw_states,
        )
    {
        n2 = Some(args.next_part.clone());
    }
    if n2.is_none()
        && let Some(shared) = args.shared_exit
        && !args.ig.contains(&part_key(shared))
        && leads_to(LeadsToArgs {
            local_data: &*args.cx.local_data.borrow(),
            gr: graph,
            code: args.code,
            from: args.n,
            part: shared,
            loops: args.cx.loops.as_slice(),
            throw_states: &*args.cx.throw_states,
            first_can_be_loop_continue: true,
        })
    {
        n2 = Some(shared.clone());
    }
    n2
}

/// Arguments for [`detect_break_create_loop`].
pub(super) struct DetectBreakCreateArgs<
    'g,
    'x,
    'c,
    's,
    'p,
    'np,
    'cr,
    'rl,
    'sp,
    'sk,
    'cd,
    'ig,
    'pr,
    'st,
    'vs,
> {
    pub(super) graph: &'g mut GraphContext,
    pub(super) cx: &'c mut PrintCx<'x>,
    pub(super) state: &'s mut PrintState,
    pub(super) part: &'p GraphPartRef,
    pub(super) next_part: &'np GraphPartRef,
    pub(super) current_ret: &'cr mut StmtList,
    pub(super) ret_local: &'rl mut StmtList,
    pub(super) stop_part: &'sp [GraphPartRef],
    pub(super) stop_part_kind: &'sk [StopPartKind],
    pub(super) code: &'cd dyn GraphSource,
    pub(super) n2: Option<GraphPartRef>,
    pub(super) ig: &'ig mut std::collections::HashSet<(i32, i32), FastBuildHasher>,
    pub(super) part_reachable: &'pr mut Option<PartBitSet>,
    pub(super) stack: &'st mut Vec<GraphPartRef>,
    pub(super) visited: &'vs mut std::collections::HashSet<(i32, i32), FastBuildHasher>,
    pub(super) recursion_level: i32,
}

/// Loop creation of [`detect_always_break_loops`];
/// `true` restarts the walk.
pub(super) fn detect_break_create_loop(
    args: DetectBreakCreateArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> bool {
    let DetectBreakCreateArgs {
        graph,
        cx,
        state,
        part,
        next_part,
        current_ret,
        ret_local,
        stop_part,
        stop_part_kind,
        code,
        n2,
        ig,
        part_reachable,
        stack,
        visited,
        recursion_level,
    } = args;
    let Some(n2_part) = n2 else {
        return false;
    };
    if n2_part.borrow().start >= code.size() {
        return false;
    }
    let el = Loop::new(
        i64::try_from(cx.loops.len()).unwrap_or(i64::MAX),
        Some(part.clone()),
        Some(n2_part.clone()),
    );
    el.borrow_mut().phase = 1;
    cx.loops.push(el.clone());
    *part_reachable = None;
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
    if !ig.contains(&part_key(next_part)) {
        stack.clear();
        stack.push(next_part.clone());
        visited.clear();
        return true;
    }
    false
}
