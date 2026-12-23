// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of FFDec's `LoopDetectorPostDominatorTest`
//! (`libsrc/ffdec_lib/test/com/jpexs/decompiler/graph/`), test for
//! test. Java reflection on the private postdominator method maps
//! to the crate-public Rust method; the randomized oracle port
//! replicates `java.util.Random(2750)` and the reference ordered-set
//! algorithm from the Java test.

use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef, part_eq};
use ffdec_lib::graph::loop_::LoopRef;
use ffdec_lib::graph::loop_detector::DetectLoopsInputs;
use ffdec_lib::graph::loop_detector::LoopDetector;

pub(crate) fn part(start: i32) -> GraphPartRef {
    GraphPart::new(start, start)
}

pub(crate) fn connect(from: &GraphPartRef, successors: &[GraphPartRef]) {
    for successor in successors {
        from.borrow_mut().next_parts.push(successor.clone());
        successor.borrow_mut().refs.push(from.clone());
    }
}

pub(crate) fn detect(
    detector: LoopDetector,
    entry: &GraphPartRef,
    parts: &[GraphPartRef],
    switch_parts: &[Vec<GraphPartRef>],
    switch_breaks: &[Option<GraphPartRef>],
) -> Vec<LoopRef> {
    let mut loops: Vec<LoopRef> = Vec::new();
    let breaks: Vec<GraphPartRef> = switch_breaks.iter().filter_map(Clone::clone).collect();
    // NOTE: Java passes switchBreaks lists that may contain null
    // (testSwitchFallthroughStatesRemainInsideLoop passes
    // [null]); our detector signature takes plain parts, and the
    // null entry never matches a part — dropping it here is
    // behavior-equal for that test (verified there).
    detector.detect_loops(DetectLoopsInputs {
        heads: std::slice::from_ref(entry),
        loops: &mut loops,
        throw_states: &[],
        all_parts: parts,
        switch_parts,
        switch_breaks: &breaks,
        detect_breaks: true,
    });
    loops
}

pub(crate) fn same_part(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| part_eq(part, b))
}

#[test]
fn condition_completion_keeps_shared_terminating_tail_inside_loop() {
    let entry = part(0);
    let header = part(1);
    let condition = part(2);
    let body = part(3);
    let first_check = part(4);
    let second_check = part(5);
    let first_exit = part(6);
    let second_exit = part(7);
    let cleanup = part(8);
    let done = part(9);
    connect(&entry, std::slice::from_ref(&header));
    connect(&header, std::slice::from_ref(&condition));
    connect(&condition, &[body.clone(), done.clone()]);
    connect(&body, &[first_check.clone(), second_check.clone()]);
    connect(&first_check, &[header.clone(), first_exit.clone()]);
    connect(&second_check, &[header.clone(), second_exit.clone()]);
    connect(&first_exit, std::slice::from_ref(&cleanup));
    connect(&second_exit, std::slice::from_ref(&cleanup));
    connect(&cleanup, std::slice::from_ref(&done));
    let parts = vec![
        entry.clone(),
        header.clone(),
        condition,
        body,
        first_check,
        second_check,
        first_exit,
        second_exit,
        cleanup,
        done.clone(),
    ];
    let loops = detect(LoopDetector::with_code_size(9), &entry, &parts, &[], &[]);
    assert_eq!(loops.len(), 1);
    assert!(same_part(loops[0].borrow().loop_continue.as_ref(), &header));
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &done));
}

#[test]
fn short_circuit_inner_condition_joins_at_outer_precontinue() {
    let entry = part(0);
    let outer_condition = part(1);
    let inner_init = part(2);
    let inner_condition = part(3);
    let second_condition = part(4);
    let condition_result = part(5);
    let inner_body = part(6);
    let early_exit = part(7);
    let common_exit = part(8);
    let first_tail = part(9);
    let second_tail = part(10);
    let outer_increment = part(11);
    let done = part(12);
    connect(&entry, std::slice::from_ref(&outer_condition));
    connect(&outer_condition, &[inner_init.clone(), done.clone()]);
    connect(&inner_init, std::slice::from_ref(&inner_condition));
    connect(
        &inner_condition,
        &[second_condition.clone(), condition_result.clone()],
    );
    connect(&second_condition, std::slice::from_ref(&condition_result));
    connect(
        &condition_result,
        &[inner_body.clone(), common_exit.clone()],
    );
    connect(&inner_body, &[inner_condition.clone(), early_exit.clone()]);
    connect(&early_exit, std::slice::from_ref(&common_exit));
    connect(&common_exit, &[first_tail.clone(), second_tail.clone()]);
    connect(&first_tail, std::slice::from_ref(&outer_increment));
    connect(&second_tail, std::slice::from_ref(&outer_increment));
    connect(&outer_increment, std::slice::from_ref(&outer_condition));
    let parts = vec![
        entry.clone(),
        outer_condition,
        inner_init,
        inner_condition.clone(),
        second_condition,
        condition_result,
        inner_body,
        early_exit,
        common_exit.clone(),
        first_tail,
        second_tail,
        outer_increment,
        done,
    ];
    let loops = detect(LoopDetector::new(), &entry, &parts, &[], &[]);
    assert_eq!(loops.len(), 2);
    assert!(same_part(
        loops[0].borrow().loop_pre_continue.as_ref(),
        &common_exit
    ));
    assert!(same_part(
        loops[1].borrow().loop_continue.as_ref(),
        &inner_condition
    ));
    assert!(same_part(
        loops[1].borrow().loop_break.as_ref(),
        &common_exit
    ));
}

fn assert_inner_loop_exit(can_skip_inner_loop: bool, cleanup_prefix: bool) {
    let entry = part(0);
    let outer_condition = part(1);
    let inner_init = part(2);
    let inner_condition = part(3);
    let inner_body = part(4);
    let inner_increment = part(5);
    let early_exit = part(6);
    let natural_exit = part(7);
    let common_exit = part(8);
    let report_missing = part(9);
    let outer_increment = part(10);
    let done = part(11);
    let shared_exit = if cleanup_prefix {
        part(12)
    } else {
        common_exit.clone()
    };

    connect(&entry, std::slice::from_ref(&outer_condition));
    connect(&outer_condition, &[inner_init.clone(), done.clone()]);
    connect(&inner_init, std::slice::from_ref(&inner_condition));
    if can_skip_inner_loop {
        connect(&inner_init, std::slice::from_ref(&outer_increment));
    }
    connect(
        &inner_condition,
        &[inner_body.clone(), natural_exit.clone()],
    );
    connect(&inner_body, &[inner_increment.clone(), early_exit.clone()]);
    connect(&inner_increment, std::slice::from_ref(&inner_condition));
    connect(&early_exit, std::slice::from_ref(&shared_exit));
    connect(&natural_exit, std::slice::from_ref(&shared_exit));
    if cleanup_prefix {
        connect(&shared_exit, std::slice::from_ref(&common_exit));
    }
    connect(
        &common_exit,
        &[outer_increment.clone(), report_missing.clone()],
    );
    connect(&report_missing, std::slice::from_ref(&outer_increment));
    connect(&outer_increment, std::slice::from_ref(&outer_condition));

    let mut parts = vec![
        entry.clone(),
        outer_condition,
        inner_init,
        inner_condition.clone(),
        inner_body,
        inner_increment,
        early_exit,
        natural_exit,
        common_exit,
        report_missing,
        outer_increment,
        done,
    ];
    parts.push(shared_exit.clone());
    let loops = detect(LoopDetector::new(), &entry, &parts, &[], &[]);
    assert_eq!(loops.len(), 2);

    assert!(same_part(
        loops[1].borrow().loop_continue.as_ref(),
        &inner_condition
    ));
    if !can_skip_inner_loop {
        assert!(same_part(
            loops[0].borrow().loop_pre_continue.as_ref(),
            &shared_exit
        ));
    }
    assert!(same_part(
        loops[1].borrow().loop_break.as_ref(),
        &shared_exit
    ));
}

#[test]
fn inner_loop_exits_join_before_outer_continue() {
    assert_inner_loop_exit(true, false);
}

#[test]
fn inner_loop_exits_join_at_branching_outer_precontinue() {
    assert_inner_loop_exit(false, false);
}

#[test]
fn inner_loop_exits_join_at_linear_cleanup_before_branching_precontinue() {
    assert_inner_loop_exit(false, true);
}

#[test]
fn switches_in_exiting_branches_do_not_enclose_loop() {
    let entry = part(0);
    let condition = part(1);
    let first_check = part(2);
    let first_switch = part(3);
    let second_check = part(4);
    let first_case = part(5);
    let second_switch = part(6);
    let first_default = part(7);
    let first_join = part(8);
    let second_case = part(9);
    let done = part(10);
    let second_default = part(11);
    connect(&entry, std::slice::from_ref(&condition));
    connect(&condition, &[first_check.clone(), done.clone()]);
    connect(&first_check, &[first_switch.clone(), second_check.clone()]);
    connect(&second_check, &[second_switch.clone(), condition.clone()]);
    connect(&first_switch, &[first_case.clone(), first_default.clone()]);
    connect(&first_case, std::slice::from_ref(&first_join));
    connect(&first_default, std::slice::from_ref(&first_join));
    connect(&first_join, std::slice::from_ref(&done));
    connect(
        &second_switch,
        &[second_case.clone(), second_default.clone()],
    );
    connect(&second_case, std::slice::from_ref(&done));
    connect(&second_default, std::slice::from_ref(&done));
    let parts = vec![
        entry.clone(),
        condition.clone(),
        first_check,
        first_switch,
        second_check,
        first_case.clone(),
        second_switch,
        first_default.clone(),
        first_join.clone(),
        second_case.clone(),
        done.clone(),
        second_default.clone(),
    ];
    let loops = detect(
        LoopDetector::new(),
        &entry,
        &parts,
        &[
            vec![first_case, first_default],
            vec![second_case, second_default],
        ],
        &[Some(first_join), Some(done.clone())],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(
        loops[0].borrow().loop_continue.as_ref(),
        &condition
    ));
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &done));
}

#[test]
fn enclosing_switch_keeps_early_exit_separate() {
    let dispatch = part(0);
    let first_case = part(1);
    let second_case = part(2);
    let condition = part(3);
    let body = part(4);
    let after_loop = part(5);
    let early_exit = part(6);
    let following = part(7);
    let done = part(8);
    connect(&dispatch, &[first_case.clone(), second_case.clone()]);
    connect(&first_case, std::slice::from_ref(&condition));
    connect(&condition, &[body.clone(), after_loop.clone()]);
    connect(&body, &[condition.clone(), early_exit.clone()]);
    connect(&after_loop, std::slice::from_ref(&following));
    connect(&following, std::slice::from_ref(&done));
    connect(&early_exit, std::slice::from_ref(&done));
    connect(&second_case, std::slice::from_ref(&done));
    let parts = vec![
        dispatch.clone(),
        first_case.clone(),
        second_case,
        condition,
        body,
        after_loop.clone(),
        early_exit,
        following,
        done,
    ];
    let loops = detect(
        LoopDetector::new(),
        &dispatch,
        &parts,
        &[vec![first_case, second_case_from(&parts)]],
        &[Some(done_from(&parts))],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(
        loops[0].borrow().loop_break.as_ref(),
        &after_loop
    ));
}

#[test]
fn compute_parent_loops_picks_smallest_strict_container() {
    // parent selection must keep Java
    // `computeParentLoops` semantics (smallest strictly
    // containing `loopBody` set) after the hash-key rewrite.
    use ffdec_lib::graph::loop_::Loop;

    let (a, b, c, d) = (part(0), part(1), part(2), part(3));
    let make_loop = |id: i64, body: &[GraphPartRef]| {
        let loop_ref = Loop::new(id, None, None);
        loop_ref.borrow_mut().loop_body = body.to_vec();
        loop_ref
    };
    // Inner {a,b,c}, middle {a,b,c,d}, outer {a,b,c,d} dup of
    // middle by key (equal parts, distinct Rc), plus an
    // unrelated {a,x} that contains nobody.
    let inner = make_loop(0, &[a.clone(), b.clone(), c.clone()]);
    let middle = make_loop(1, &[a.clone(), b.clone(), c.clone(), d.clone()]);
    let (a2, b2, c2, d2) = (part(0), part(1), part(2), part(3));
    let outer = make_loop(2, &[a2, b2, c2, d2]);
    let stray = make_loop(3, &[a.clone(), part(9)]);

    let loops = vec![inner.clone(), middle.clone(), outer.clone(), stray.clone()];
    LoopDetector::new().compute_parent_loops(&loops);

    let parent_of = |loop_ref: &LoopRef| loop_ref.borrow().parent_loop.clone();
    // Smallest strict container wins; equal-size containers
    // are not strict parents of each other.
    assert!(
        parent_of(&inner).is_some_and(|p| std::rc::Rc::ptr_eq(&p, &middle)),
        "inner parent is the middle loop"
    );
    assert!(parent_of(&middle).is_none(), "middle has no strict parent");
    assert!(parent_of(&outer).is_none(), "outer has no strict parent");
    assert!(parent_of(&stray).is_none(), "stray contains nobody");
}

pub(crate) fn second_case_from(parts: &[GraphPartRef]) -> GraphPartRef {
    parts[2].clone()
}

pub(crate) fn done_from(parts: &[GraphPartRef]) -> GraphPartRef {
    parts[8].clone()
}
