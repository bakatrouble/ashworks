// SPDX-License-Identifier: LGPL-3.0-or-later
//!  regression tests: `Debug` formatting must not
//! recurse through the cyclic `GraphPart` graph.
//!
//! The fresh Games sweep recorded 22 `cli-error`
//! core dumps, all native stack overflows. gdb on the
//! smallest repro (towerblocks.swf) showed the overflow in
//! derived `Debug` formatting: `ir::convert::expr_label`
//! formatted a whole `IfItem` with `{:?}` to steal its type
//! name, and `IfItem`'s derived `Debug` reaches
//! `decision_part`/`on_true_part`/`on_false_part`
//! `GraphPartRef`s whose `next_parts`/`refs` edges cycle
//! (loop back edges), so formatting never terminated.

use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::ir::convert::expr_label;

/// Two parts pointing at each other via both edge lists,
/// the shape a loop back edge produces.
fn cyclic_parts() -> (GraphPartRef, GraphPartRef) {
    let a = GraphPart::new(0, 3);
    let b = GraphPart::new(4, 9);
    a.borrow_mut().next_parts.push(b.clone());
    b.borrow_mut().next_parts.push(a.clone());
    a.borrow_mut().refs.push(b.clone());
    b.borrow_mut().refs.push(a.clone());
    (a, b)
}

#[test]
fn graph_part_debug_terminates_on_cycle() {
    let (a, _b) = cyclic_parts();
    let text = format!("{:?}", a.borrow());
    assert!(text.contains("GraphPart"), "{text}");
    assert!(text.contains("start: 0"), "{text}");
    assert!(text.contains("end: 3"), "{text}");
    // Edge lists print as counts, never as nested parts.
    assert!(text.contains("next_parts: 1"), "{text}");
    assert!(text.contains("refs: 1"), "{text}");
    assert_eq!(text.matches("GraphPart").count(), 1, "{text}");
}

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by ensure_unit above"
)]
fn id(boxed: Box<dyn GraphTargetItem>) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

#[test]
fn expr_label_on_if_item_with_cyclic_parts() {
    let (a, _b) = cyclic_parts();
    let mut item = IfItem::new(
        None,
        None,
        None,
        id(Box::new(TrueItem::new(None, None, None))),
        Vec::new(),
        Vec::new(),
    );
    item.decision_part = Some(a.clone());
    item.on_true_part = Some(a.clone());
    item.on_false_part = Some(a);
    let label = expr_label(id(Box::new(item)));
    assert_eq!(label, "IfItem");
}

#[test]
fn expr_label_on_plain_item() {
    let item = TrueItem::new(None, None, None);
    let label = expr_label(id(Box::new(item)));
    assert_eq!(label, "TrueItem");
}
