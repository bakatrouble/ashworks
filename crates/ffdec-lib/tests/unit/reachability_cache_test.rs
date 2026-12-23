// SPDX-License-Identifier: LGPL-3.0-or-later
//! `PartBitSet` range/intersection semantics:
//! Java `BitSet` behavior behind the postdominator fixed
//! point and reachability cache.

use ffdec_lib::graph::graph_part::reachability::LeadsToInputs;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::BaseLocalDataBase;
use ffdec_lib::graph::GraphContext;
use ffdec_lib::graph::graph_part::GraphPart;
use ffdec_lib::graph::graph_part::GraphPartRef;
use ffdec_lib::graph::graph_part::part_key;
use ffdec_lib::graph::graph_part::reachability::get_reachable_parts as walk_reachable_parts;
use ffdec_lib::graph::graph_part::reachability::leads_to;
use ffdec_lib::graph::graph_source::GraphSource;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::loop_::LoopRef;
use ffdec_lib::graph::reachability::reachability_cache::GraphPartBitSet;
use ffdec_lib::graph::reachability::reachability_plumbing::get_reachability_part_index;
use ffdec_lib::graph::throw_state::ThrowState;

use crate::graph_test::{StubCode, StubInsn, link};
use ffdec_lib::graph::new_graph_context;
use ffdec_lib::graph::reachability::reachable_parts::get_reachable_parts;

#[test]
fn all_set_covers_exact_range() {
    for len in [0usize, 1, 63, 64, 65, 130] {
        let bits = GraphPartBitSet::all_set(len);
        for index in 0..len {
            assert!(bits.get(index), "len {len} index {index}");
        }
        assert!(!bits.get(len), "len {len} past end");
    }
}

#[test]
fn and_with_intersects_and_trims() {
    let mut left = GraphPartBitSet::all_set(130);
    left.and_with(&GraphPartBitSet::all_set(65));
    assert!(left.get(64));
    assert!(!left.get(65));
    assert!(!left.get(129));
    // Logical equality ignores trailing zero words.
    let mut sparse = GraphPartBitSet::new();
    sparse.set(64);
    left.and_with(&sparse);
    assert!(left.get(64));
    assert!(!left.get(0));
    assert_eq!(left, sparse);
}

/// Diamond + cycle graph with a phase-1 blocked continue
/// at p3 and a throw edge p1 -> p5 (closure and
/// graph-reach memo fixtures).
fn build_fixture() -> (
    GraphContext,
    BaseLocalDataBase,
    Rc<dyn GraphSource>,
    Vec<GraphPartRef>,
    LoopRef,
    ThrowState,
) {
    let code = StubCode::rc(vec![StubInsn::nop(); 6]);
    let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let parts: Vec<GraphPartRef> = (0..6).map(|i| GraphPart::new(i, i)).collect();
    link(&parts[0], &[parts[1].clone(), parts[2].clone()]);
    link(&parts[1], std::slice::from_ref(&parts[3]));
    link(&parts[2], std::slice::from_ref(&parts[3]));
    link(&parts[3], std::slice::from_ref(&parts[4]));
    link(&parts[4], &[parts[3].clone(), parts[5].clone()]);
    let blocked_loop = Loop::new(0, Some(parts[3].clone()), None);
    blocked_loop.borrow_mut().phase = 1;
    let mut throw_state = ThrowState::new(0);
    throw_state.target_part = Some(parts[5].clone());
    throw_state.add_throwing_part(parts[1].clone());
    (
        graph,
        BaseLocalDataBase::new(),
        code,
        parts,
        blocked_loop,
        throw_state,
    )
}

#[test]
fn closure_answers_match_walks_on_blocked_and_throw_graph() {
    let (mut walk_graph, walk_ld, walk_code, walk_parts, walk_loop, walk_throw) = build_fixture();
    let (mut closure_graph, closure_ld, closure_code, closure_parts, closure_loop, closure_throw) =
        build_fixture();
    let walk_loops = vec![walk_loop];
    let walk_throws = vec![walk_throw];
    let closure_loops = vec![closure_loop];
    let closure_throws = vec![closure_throw];
    for from in 0..6 {
        for first in [false, true] {
            let expected_bits = walk_reachable_parts(
                &walk_ld,
                &mut walk_graph,
                walk_code.as_ref(),
                &walk_parts[from],
                &walk_loops,
                &walk_throws,
                first,
            );
            for to in 0..6 {
                let expected = expected_bits.get(get_reachability_part_index(
                    &mut walk_graph,
                    &walk_parts[to],
                ));
                // Query twice: closure build on the first
                // miss, closure hit afterwards; both must
                // equal the walk bit set.
                for _ in 0..2 {
                    let got = leads_to(LeadsToInputs {
                        local_data: &closure_ld,
                        gr: &mut closure_graph,
                        code: closure_code.as_ref(),
                        from: &closure_parts[from],
                        part: &closure_parts[to],
                        loops: &closure_loops,
                        throw_states: &closure_throws,
                        first_can_be_loop_continue: first,
                    });
                    assert_eq!(got, expected, "from {from} to {to} first={first}");
                }
            }
        }
    }
    // Blocked-entry semantics spot checks (closure path):
    // a blocked part still counts as a direct successor,
    // but is not expanded unless first-can-be-continue.
    assert!(leads_to(LeadsToInputs {
        local_data: &closure_ld,
        gr: &mut closure_graph,
        code: closure_code.as_ref(),
        from: &closure_parts[0],
        part: &closure_parts[3],
        loops: &closure_loops,
        throw_states: &closure_throws,
        first_can_be_loop_continue: false,
    }));
    assert!(!leads_to(LeadsToInputs {
        local_data: &closure_ld,
        gr: &mut closure_graph,
        code: closure_code.as_ref(),
        from: &closure_parts[0],
        part: &closure_parts[4],
        loops: &closure_loops,
        throw_states: &closure_throws,
        first_can_be_loop_continue: false,
    }));
    assert!(leads_to(LeadsToInputs {
        local_data: &closure_ld,
        gr: &mut closure_graph,
        code: closure_code.as_ref(),
        from: &closure_parts[3],
        part: &closure_parts[4],
        loops: &closure_loops,
        throw_states: &closure_throws,
        first_can_be_loop_continue: true,
    }));
}

#[test]
fn graphreach_memo_repeats_and_invalidates_on_phase_flip() {
    let (mut graph, ld, _code, parts, blocked_loop, throw_state) = build_fixture();
    let loops = vec![blocked_loop.clone()];
    let throws = vec![throw_state];
    let keys_of = |graph: &mut GraphContext, phase_loops: &[LoopRef]| {
        let mut ret: Vec<GraphPartRef> = Vec::new();
        get_reachable_parts(graph, &ld, &parts[0], &mut ret, phase_loops, &throws);
        ret.iter().map(part_key).collect::<Vec<_>>()
    };
    let first = keys_of(&mut graph, &loops);
    // Repeat call: memo hit, identical order.
    let second = keys_of(&mut graph, &loops);
    assert_eq!(first, second);
    // Phase-1 continue p3 is filtered as a successor, but
    // the throw target p5 from p1 is included.
    assert!(!first.contains(&(3, 3)), "blocked p3 leaked: {first:?}");
    assert!(first.contains(&(5, 5)), "throw target missing: {first:?}");
    // Phase flip changes the effective snapshot: the memo
    // must not serve the stale set.
    blocked_loop.borrow_mut().phase = 0;
    let third = keys_of(&mut graph, &loops);
    assert!(third.contains(&(3, 3)), "p3 missing after flip: {third:?}");
    assert!(third.contains(&(4, 4)), "p4 missing after flip: {third:?}");
}

/// Chain longer than the closure node cap: the first
/// build truncates at the cap (frontier dependents are
/// incomplete), and layered extensions cover the tail.
/// Every sampled answer must equal the walk's bit set.
#[test]
fn closure_truncated_chain_matches_walks() {
    const N: i32 = 9000;
    let build = || {
        let code = StubCode::rc(vec![StubInsn::nop(); N as usize]);
        let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
        let parts: Vec<GraphPartRef> = (0..N).map(|i| GraphPart::new(i, i)).collect();
        for pair in parts.windows(2) {
            link(&pair[0], std::slice::from_ref(&pair[1]));
        }
        (graph, BaseLocalDataBase::new(), code, parts)
    };
    let (mut walk_graph, walk_ld, walk_code, walk_parts) = build();
    let (mut closure_graph, closure_ld, closure_code, closure_parts) = build();
    for &from in &[0usize, 4096, 8191, 8192, 8999] {
        let expected_bits = walk_reachable_parts(
            &walk_ld,
            &mut walk_graph,
            walk_code.as_ref(),
            &walk_parts[from],
            &[],
            &[],
            false,
        );
        for &to in &[0usize, 4096, 8191, 8192, 8999] {
            let expected = expected_bits.get(get_reachability_part_index(
                &mut walk_graph,
                &walk_parts[to],
            ));
            for _ in 0..2 {
                let got = leads_to(LeadsToInputs {
                    local_data: &closure_ld,
                    gr: &mut closure_graph,
                    code: closure_code.as_ref(),
                    from: &closure_parts[from],
                    part: &closure_parts[to],
                    loops: &[],
                    throw_states: &[],
                    first_can_be_loop_continue: false,
                });
                assert_eq!(got, expected, "chain from {from} to {to}");
            }
        }
    }
}

#[test]
fn set_grows_and_reads_back() {
    let mut bits = GraphPartBitSet::new();
    bits.set(0);
    bits.set(200);
    assert!(bits.get(0));
    assert!(bits.get(200));
    assert!(!bits.get(1));
    assert!(!bits.get(201));
}
