// SPDX-License-Identifier: LGPL-3.0-or-later
//! TweenDetectionBudget tests (moved from the
//! src module test block; layout rule: no
//! `#[cfg(test)]` under src/).

use ffdec_lib::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

#[test]
fn budget_formulas_match_java() {
    // TweenDetectionBudget.java:31-35.
    let budget = TweenDetectionBudget::new(100, 10);
    assert_eq!(budget.maximum_frame_span(), 3 + 1000);
    assert_eq!(budget.remaining(), 4096 + 10 * (32 + 10000));
    let frames: Vec<i64> = (0..20).collect();
    assert_eq!(budget.last_candidate(&frames, 0, 19), 19);
    let small = TweenDetectionBudget::new(0, 0);
    assert_eq!(small.maximum_frame_span(), 3);
    assert_eq!(small.last_candidate(&frames, 0, 19), 3);
}

#[test]
fn consume_exhausts() {
    let mut budget = TweenDetectionBudget::new(100, 0);
    assert_eq!(budget.consume(4096), Ok(()));
    assert_eq!(budget.consume(1), Err(BudgetExhausted));
    assert_eq!(budget.remaining(), 0);
}
