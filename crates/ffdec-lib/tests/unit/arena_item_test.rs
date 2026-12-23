// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena store tests (lifecycle, sharing, copy counting).

use ffdec_lib::graph::item_arena::{ItemArena, ItemId, copied_items, live_items};
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::integer_value_type_item::IntegerValueTypeItem;
use ffdec_lib::graph::unit_arena::must_rc;
use ffdec_lib::graph::unit_arena::open_unit;

fn test_item(value: i32) -> IntegerValueItem {
    IntegerValueItem::new(None, None, None, value)
}

fn value_of(arena: &ItemArena, id: ItemId) -> i32 {
    arena
        .get(id)
        .as_item::<IntegerValueItem>()
        .expect("test item")
        .int_value()
}

#[test]
fn alloc_get_and_ids_restart_per_arena() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(test_item(1)));
    let b = arena.alloc(Box::new(test_item(2)));
    assert_eq!((a.raw(), b.raw()), (0, 1));
    assert_eq!(value_of(&arena, a), 1);
    assert_eq!(value_of(&arena, b), 2);
    assert_eq!(arena.nodes_created(), 2);

    let mut fresh = ItemArena::new();
    let c = fresh.alloc(Box::new(test_item(3)));
    assert_eq!(c.raw(), 0);
}

#[test]
fn share_returns_same_id_without_copying() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(test_item(7)));
    let before = copied_items();
    assert_eq!(arena.share(a), a);
    assert_eq!(arena.len(), 1);
    assert_eq!(copied_items(), before);
}

#[test]
fn copy_subtree_allocates_fresh_counted_id() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(test_item(9)));
    let before = copied_items();
    let copy = arena.copy_subtree(a);
    assert_ne!(copy, a);
    assert_eq!(value_of(&arena, copy), 9);
    assert_eq!(arena.len(), 2);
    assert!(copied_items() > before);
}

#[test]
fn live_counter_returns_to_baseline_on_drop() {
    let before = live_items();
    {
        let mut arena = ItemArena::new();
        arena.alloc(Box::new(test_item(1)));
        arena.alloc(Box::new(test_item(2)));
        assert_eq!(live_items(), before + 2);
    }
    assert_eq!(live_items(), before);
}

/// Builds a small translate-stack unit and renders its
/// output block (determinism fixture for part (e)).
fn build_and_render() -> String {
    use ffdec_lib::graph::item_arena::alloc_current;
    use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
    use ffdec_lib::graph::model::local_data::{RenderState, SharedContext};
    use ffdec_lib::graph::translate_stack::TranslateStack;

    let mut stack = TranslateStack::new(None);
    stack.push(alloc_current(Box::new(IntegerValueItem::new(
        None, None, None, 41,
    ))));
    stack.push(alloc_current(Box::new(IntegerValueItem::new(
        None, None, None, 1,
    ))));
    let mut out = Vec::new();
    stack.finish_block(&mut out);
    out.iter()
        .map(|id| {
            must_rc(*id)
                .tokens(&SharedContext::empty(), &RenderState::new())
                .render_as2()
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[test]
fn same_unit_translated_twice_is_byte_identical() {
    assert_eq!(build_and_render(), build_and_render());
}

#[test]
fn concurrent_units_match_sequential_output() {
    let sequential = build_and_render();
    let concurrent = std::thread::spawn(build_and_render)
        .join()
        .expect("worker thread");
    assert_eq!(concurrent, sequential);
}

#[test]
fn panic_abort_drops_unit_and_next_unit_restarts() {
    // Fresh thread: thread-local unit arenas start clean.
    let worker = std::thread::spawn(|| {
        let before = live_items();
        let result = std::panic::catch_unwind(|| {
            let (arena, _guard) = open_unit();
            for _ in 0..3 {
                arena.borrow_mut().alloc(Box::new(test_item(1)));
            }
            // Same trip the print budget raises mid-unit
            // (target_base check_print_budget); the guard
            // discipline under unwind is what is asserted.
            panic!("printGraph work budget exceeded.");
        });
        assert!(result.is_err());
        assert_eq!(live_items(), before);
        let (arena, _guard) = open_unit();
        let id = arena.borrow_mut().alloc(Box::new(test_item(9)));
        assert_eq!(id.raw(), 0);
    });
    worker.join().expect("panic-safety worker");
}
