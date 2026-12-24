// SPDX-License-Identifier: LGPL-3.0-or-later
//! Resource fixtures:
//! synthetic offender-pattern builders (see
//! `tests/fixtures/arena/builders.rs`) run as their own
//! tests (nextest per-test processes, so peak-RSS
//! attribution via `/proc` VmHWM is sound). Each asserts a
//! wall-time ceiling, a peak-RSS delta ceiling, and exact
//! arena counters at build time.

#[path = "../fixtures/arena/builders.rs"]
mod builders;

use std::time::Instant;

use ffdec_graph::graph_target_item::target_base::enter_print_session;
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::item_arena::{copied_items, copy_subtree_calls};
use ffdec_graph::model::local_data::{RenderState, SharedContext};
use ffdec_graph::print::graph_to_string::graph_to_tokens;
use ffdec_graph::unit_arena::must_rc;
use ffdec_graph::unit_arena::open_unit;

/// Peak RSS in KiB (Linux `VmHWM` high-water mark, the
/// same quantity `getrusage(RUSAGE_SELF).ru_maxrss`
/// reports; read via `/proc` to stay in safe std).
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
fn render(root: ItemId) -> String {
    must_rc(root)
        .tokens(&SharedContext::empty(), &RenderState::new())
        .render_as2()
}

#[test]
fn nested_functions_pattern_shares_without_deep_copies() {
    let (arena, _guard) = open_unit();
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
    let (arena, _guard) = open_unit();
    let rss_before = peak_rss_kib();
    let start = Instant::now();
    let root = builders::budget_dag(22);
    assert_eq!(arena.borrow().nodes_created(), 23);
    // Deep-copying the shared DAG walks every path (2^22
    // node visits over 23 arena nodes); inside a print
    // session the arena-copy budget trips at the crossing
    // with the historical print message.
    let _session = enter_print_session(1);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        arena.borrow_mut().copy_subtree(root)
    }));
    let elapsed = start.elapsed();
    let rss_delta = peak_rss_kib() - rss_before;
    eprintln!("budget: wall={elapsed:?} rss_delta_kib={rss_delta}");
    let err = result.expect_err("budget DAG print must trip the copy budget");
    let owned;
    let message = if let Some(e) = err.downcast_ref::<Box<dyn std::error::Error + Send + Sync>>() {
        owned = e.to_string();
        &owned
    } else if let Some(s) = err.downcast_ref::<&str>() {
        s
    } else if let Some(s) = err.downcast_ref::<String>() {
        s
    } else {
        ""
    };
    assert_eq!(message, "printGraph work budget exceeded.");
    assert!(elapsed.as_secs() < 10, "wall ceiling: {elapsed:?}");
    assert!(
        rss_delta < 1024 * 1024,
        "rss delta ceiling (bounded trip, not the historical 59 GB): {rss_delta} KiB"
    );
}

#[test]
fn straight_line_scale_completes_bounded() {
    let (arena, _guard) = open_unit();
    let rss_before = peak_rss_kib();
    let start = Instant::now();
    let roots = builders::straight_line(106_000);
    let nodes_at_build = arena.borrow().nodes_created();
    let subtree_calls_before = copy_subtree_calls();
    let text = graph_to_tokens(&roots, &SharedContext::empty(), &RenderState::new()).render_as2();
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
