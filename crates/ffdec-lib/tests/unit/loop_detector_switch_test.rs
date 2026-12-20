// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch-case scenarios of the `LoopDetectorPostDominatorTest`
//! port (split of `loop_detector_test.rs` at the switch seam for
//! the <400-line layout limit; shared helpers live in
//! `loop_detector_test`).

use ffdec_lib::graph::graph_part::GraphPartRef;
use ffdec_lib::graph::loop_detector::LoopDetector;

use crate::loop_detector_test::{connect, detect, part, same_part};

#[test]
fn switch_fallthrough_keeps_exit_of_loop_inside_case() {
    let dispatch = part(0);
    let empty_case = part(1);
    let loop_case = part(2);
    let condition = part(3);
    let body = part(4);
    let done = part(5);
    connect(
        &dispatch,
        &[empty_case.clone(), loop_case.clone(), done.clone()],
    );
    connect(&empty_case, std::slice::from_ref(&done));
    connect(&loop_case, std::slice::from_ref(&condition));
    connect(&condition, &[body.clone(), done.clone()]);
    connect(&body, std::slice::from_ref(&condition));
    let parts = vec![
        dispatch.clone(),
        empty_case.clone(),
        loop_case,
        condition.clone(),
        body,
        done.clone(),
    ];
    let loops = detect(
        LoopDetector::new(),
        &dispatch,
        &parts,
        &[vec![empty_case, loop_case_from(&parts), done.clone()]],
        &[Some(done.clone())],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(
        loops[0].borrow().loop_continue.as_ref(),
        &condition
    ));
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &done));
}

fn loop_case_from(parts: &[GraphPartRef]) -> GraphPartRef {
    parts[2].clone()
}

#[test]
fn grouped_switch_cases_keep_every_loop_exit() {
    let entry = part(0);
    let dispatch = part(1);
    let first_exit = part(2);
    let body = part(3);
    let last_exit = part(4);
    let done = part(5);
    connect(&entry, std::slice::from_ref(&dispatch));
    connect(
        &dispatch,
        &[
            first_exit.clone(),
            first_exit.clone(),
            body.clone(),
            body.clone(),
            last_exit.clone(),
        ],
    );
    connect(&body, std::slice::from_ref(&dispatch));
    connect(&first_exit, std::slice::from_ref(&done));
    connect(&last_exit, std::slice::from_ref(&done));
    let parts = vec![
        entry.clone(),
        dispatch,
        first_exit.clone(),
        body.clone(),
        last_exit.clone(),
        done.clone(),
    ];
    let loops = detect(
        LoopDetector::new(),
        &entry,
        &parts,
        &[vec![
            first_exit.clone(),
            first_exit.clone(),
            body.clone(),
            body.clone(),
            last_exit.clone(),
        ]],
        &[Some(done.clone())],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &done));
}

#[test]
fn loop_exit_fallback_prefers_tail_shared_by_more_paths() {
    let condition = part(0);
    let first_check = part(1);
    let second_check = part(2);
    let body = part(3);
    let prefix = part(4);
    let alternate = part(5);
    let shared = part(6);
    let other_first = part(7);
    let other_second = part(8);
    let other_shared = part(9);
    connect(
        &condition,
        &[
            first_check.clone(),
            second_check.clone(),
            alternate.clone(),
            shared.clone(),
            other_first.clone(),
            other_second.clone(),
        ],
    );
    connect(&first_check, &[body.clone(), prefix.clone()]);
    connect(&second_check, &[body.clone(), prefix.clone()]);
    connect(&body, std::slice::from_ref(&condition));
    connect(&prefix, std::slice::from_ref(&shared));
    connect(&alternate, std::slice::from_ref(&shared));
    connect(&other_first, std::slice::from_ref(&other_shared));
    connect(&other_second, std::slice::from_ref(&other_shared));
    let parts = vec![
        condition.clone(),
        first_check,
        second_check,
        body,
        prefix,
        alternate,
        shared.clone(),
        other_first,
        other_second,
        other_shared,
    ];
    let loops = detect(LoopDetector::new(), &condition, &parts, &[], &[]);
    assert_eq!(loops.len(), 1);
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &shared));
}

#[test]
fn switch_fallthrough_states_remain_inside_loop() {
    let entry = part(0);
    let header = part(1);
    let dispatch = part(2);
    let step = part(3);
    let first = part(4);
    let second = part(5);
    let fallback = part(6);
    let route = part(7);
    let done = part(8);
    let failed = part(9);
    connect(&entry, std::slice::from_ref(&header));
    connect(&header, std::slice::from_ref(&dispatch));
    connect(
        &dispatch,
        &[
            step.clone(),
            first.clone(),
            second.clone(),
            fallback.clone(),
        ],
    );
    connect(&step, &[header.clone(), route.clone()]);
    connect(&route, std::slice::from_ref(&first));
    connect(&first, std::slice::from_ref(&second));
    connect(&second, std::slice::from_ref(&done));
    connect(&fallback, std::slice::from_ref(&failed));
    let parts = vec![
        entry.clone(),
        header.clone(),
        dispatch,
        step.clone(),
        first.clone(),
        second.clone(),
        fallback.clone(),
        route,
        done,
        failed,
    ];
    let loops = detect(
        LoopDetector::new(),
        &entry,
        &parts,
        &[vec![step, first, second, fallback]],
        &[None],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(loops[0].borrow().loop_continue.as_ref(), &header));
    assert!(
        loops[0].borrow().loop_break.is_none(),
        "a switch state must not split its fallthrough continuation"
    );
}

#[test]
fn loop_inside_switch_can_exit_to_following_case() {
    let dispatch = part(0);
    let first = part(1);
    let condition = part(2);
    let body = part(3);
    let second = part(4);
    let third = part(5);
    let done = part(6);
    connect(&dispatch, &[first.clone(), second.clone(), third.clone()]);
    connect(&first, std::slice::from_ref(&condition));
    connect(&condition, &[body.clone(), second.clone()]);
    connect(&body, std::slice::from_ref(&condition));
    connect(&second, std::slice::from_ref(&third));
    connect(&third, std::slice::from_ref(&done));
    let parts = vec![
        dispatch.clone(),
        first.clone(),
        condition,
        body,
        second.clone(),
        third,
        done,
    ];
    let loops = detect(
        LoopDetector::new(),
        &dispatch,
        &parts,
        &[vec![first, second.clone(), third_from(&parts)]],
        &[Some(done_from2(&parts))],
    );
    assert_eq!(loops.len(), 1);
    assert!(same_part(loops[0].borrow().loop_break.as_ref(), &second));
}

fn third_from(parts: &[GraphPartRef]) -> GraphPartRef {
    parts[5].clone()
}

fn done_from2(parts: &[GraphPartRef]) -> GraphPartRef {
    parts[6].clone()
}
