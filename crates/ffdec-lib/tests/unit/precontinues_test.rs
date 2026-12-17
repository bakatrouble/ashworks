// SPDX-License-Identifier: LGPL-3.0-or-later
//! Precontinue-detector tests with expectations traced through
//! `GraphPrecontinueDetector.java` on hand-built part graphs.

use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef, part_eq};
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::precontinues::graph_precontinue_detector::GraphPrecontinueDetector;

fn part(start: i32) -> GraphPartRef {
    GraphPart::new(start, start)
}

/// Wires `from -> to` in both directions (refs + nextParts), as
/// `Graph.makeGraph` does.
fn link(from: &GraphPartRef, to: &GraphPartRef) {
    from.borrow_mut().next_parts.push(to.clone());
    to.borrow_mut().refs.push(from.clone());
}

#[test]
fn no_single_backedge_loop_is_noop() {
    let a = part(0);
    let b = part(1);
    link(&a, &b);
    let loop_ref = Loop::new(1, Some(b.clone()), None);
    loop_ref.borrow_mut().back_edges = vec![a.clone(), b.clone()];
    let detector = GraphPrecontinueDetector::new();
    let heads = vec![a.clone()];
    let loops_arg = vec![loop_ref.clone()];
    detector.detect_precontinues(&heads, &[a, b], &loops_arg, &[]);
    assert!(loop_ref.borrow().loop_pre_continue.is_none());
}

#[test]
fn branch_backedge_precontinue_uses_prev_node() {
    // E -> C -+-> B -+-> P -+-> C (continue target)
    //         |     |     +-> X (loop exit)
    //         |     +-> X2 (loopBreak, B's other successor)
    //         +-> X
    // backEdges = [P], loopContinue = C, loopBreak = X2.
    // Java trace: no join/if/while fold applies (every candidate
    // chain head has a branching successor or a multi-prev next).
    // Final step: node P has no parent, single prev B; B.next =
    // [P, X2] and X2 == loopBreak, so node becomes B
    // (usePreNode) and loopPreContinue = B.graphPart.
    let entry = part(0);
    let cond = part(2);
    let body = part(3);
    let inc = part(4);
    let exit = part(5);
    let exit2 = part(6);
    link(&entry, &cond);
    link(&cond, &body);
    link(&cond, &exit);
    link(&body, &inc);
    link(&body, &exit2);
    link(&inc, &cond);
    link(&inc, &exit);
    let loop_ref = Loop::new(1, Some(cond.clone()), Some(exit2.clone()));
    loop_ref.borrow_mut().back_edges = vec![inc.clone()];
    let detector = GraphPrecontinueDetector::new();
    let heads = vec![entry.clone()];
    let loops_arg = vec![loop_ref.clone()];
    detector.detect_precontinues(
        &heads,
        &[entry, cond.clone(), body.clone(), inc.clone(), exit, exit2],
        &loops_arg,
        &[],
    );
    let precontinue = loop_ref.borrow().loop_pre_continue.clone();
    assert!(
        precontinue
            .as_ref()
            .is_some_and(|part| part_eq(part, &body)),
        "precontinue must be B via the usePreNode branch"
    );
}

#[test]
fn while_loop_fold_makes_whole_loop_no_precontinue() {
    // C -> B -> C, C -> X. handleWhile folds C+B into a WhileNode
    // whose graphPart is C; the backedge part B's parent chain
    // reaches loopContinue C -> wholeLoop, no precontinue.
    let entry = part(0);
    let cond = part(1);
    let body = part(2);
    let exit = part(3);
    link(&entry, &cond);
    link(&cond, &body);
    link(&cond, &exit);
    link(&body, &cond);
    // B.prev must be exactly [C] for the while fold; entry->C
    // makes C.prev = [entry, B], which the fold does not check.
    let loop_ref = Loop::new(1, Some(cond.clone()), Some(exit.clone()));
    loop_ref.borrow_mut().back_edges = vec![body.clone()];
    let detector = GraphPrecontinueDetector::new();
    let heads = vec![entry.clone()];
    let loops_arg = vec![loop_ref.clone()];
    detector.detect_precontinues(&heads, &[entry, cond, body, exit], &loops_arg, &[]);
    // The while fold makes B's parent chain reach loopContinue
    // (C.graphPart) -> wholeLoop, so no precontinue is assigned.
    assert!(loop_ref.borrow().loop_pre_continue.is_none());
}
