// SPDX-License-Identifier: LGPL-3.0-or-later
//! Resource fixtures (FLEX-396 completeness part (d)):
//! synthetic offender-pattern builders (see
//! `tests/fixtures/arena/builders.rs`) run as their own
//! tests (nextest per-test processes, so peak-RSS
//! attribution via `/proc` VmHWM is sound). Each asserts a
//! wall-time ceiling, a peak-RSS delta ceiling, and exact
//! arena counters at build time.

#[path = "../fixtures/arena/builders.rs"]
mod builders;

use std::time::Instant;

use ffdec_lib::graph::item_arena::{copied_items, copy_subtree_calls};
use ffdec_lib::graph::model::local_data::LocalData;

/// Peak RSS in KiB (Linux `VmHWM` high-water mark, the
/// same quantity `getrusage(RUSAGE_SELF).ru_maxrss`
/// reports; read via `/proc` to stay in safe std).
#[expect(
    clippy::expect_used,
    reason = "test helper: /proc/self/status is readable on the test host"
)]
fn peak_rss_kib() -> i64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status readable");
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(i64::MAX);
        }
    }
    i64::MAX
}

/// Renders the root item to AS2 source text.
fn render(root: ffdec_lib::graph::item_arena::ItemId) -> String {
    ffdec_lib::graph::unit_arena::must_rc(root)
        .tokens(&LocalData::empty())
        .render_as2()
}

#[test]
fn nested_functions_pattern_shares_without_deep_copies() {
    let (arena, _guard) = ffdec_lib::graph::unit_arena::open_unit();
    let rss_before = peak_rss_kib();
    let start = Instant::now();
    let root = builders::nested_functions(400);
    let nodes_at_build = arena.borrow().nodes_created();
    let subtree_calls_before = copy_subtree_calls();
    let copied_before = copied_items();
    let text = render(root);
    let elapsed = start.elapsed();
    let rss_delta = peak_rss_kib() - rss_before;
    eprintln!(
        "nested: nodes={nodes_at_build} subtree_calls={} copied={} wall={elapsed:?} rss_delta_kib={rss_delta} out_len={}",
        copy_subtree_calls() - subtree_calls_before,
        copied_items() - copied_before,
        text.len()
    );
    assert_eq!(nodes_at_build, 800);
    assert_eq!(copy_subtree_calls() - subtree_calls_before, 0);
    assert!(elapsed.as_secs() < 10, "wall ceiling: {elapsed:?}");
    assert!(rss_delta < 512 * 1024, "rss delta ceiling: {rss_delta} KiB");
    assert!(!text.is_empty());
}

#[test]
fn budget_dag_trips_copy_budget_with_identical_error() {
    let (arena, _guard) = ffdec_lib::graph::unit_arena::open_unit();
    let rss_before = peak_rss_kib();
    let start = Instant::now();
    let root = builders::budget_dag(22);
    assert_eq!(arena.borrow().nodes_created(), 23);
    // Deep-copying the shared DAG walks every path (2^22
    // node visits over 23 arena nodes); inside a print
    // session the arena-copy budget trips at the crossing
    // with the historical print message.
    let _session = ffdec_lib::graph::graph_target_item::target_base::enter_print_session(1);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        arena.borrow_mut().copy_subtree(root)
    }));
    let elapsed = start.elapsed();
    let rss_delta = peak_rss_kib() - rss_before;
    eprintln!("budget: wall={elapsed:?} rss_delta_kib={rss_delta}");
    let err = result.expect_err("budget DAG print must trip the copy budget");
    let message = err.downcast_ref::<&str>().map_or_else(
        || err.downcast_ref::<String>().map_or("", String::as_str),
        |s| s,
    );
    assert_eq!(message, "printGraph work budget exceeded.");
    assert!(elapsed.as_secs() < 10, "wall ceiling: {elapsed:?}");
    assert!(
        rss_delta < 1024 * 1024,
        "rss delta ceiling (bounded trip, not the historical 59 GB): {rss_delta} KiB"
    );
}

#[test]
fn straight_line_scale_completes_bounded() {
    let (arena, _guard) = ffdec_lib::graph::unit_arena::open_unit();
    let rss_before = peak_rss_kib();
    let start = Instant::now();
    let roots = builders::straight_line(106_000);
    let nodes_at_build = arena.borrow().nodes_created();
    let subtree_calls_before = copy_subtree_calls();
    let text =
        ffdec_lib::graph::graph::Graph::graph_to_tokens(&roots, &LocalData::empty()).render_as2();
    let elapsed = start.elapsed();
    let rss_delta = peak_rss_kib() - rss_before;
    eprintln!(
        "straight: nodes={nodes_at_build} subtree_calls={} wall={elapsed:?} rss_delta_kib={rss_delta} out_len={}",
        copy_subtree_calls() - subtree_calls_before,
        text.len()
    );
    assert_eq!(nodes_at_build, 106_000);
    assert_eq!(copy_subtree_calls() - subtree_calls_before, 0);
    assert!(elapsed.as_secs() < 10, "wall ceiling: {elapsed:?}");
    assert!(rss_delta < 512 * 1024, "rss delta ceiling: {rss_delta} KiB");
    assert!(!text.is_empty());
}
