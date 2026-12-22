// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena store tests (lifecycle, sharing, copy counting).

use std::fmt::Debug;

use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::graph_target_item::target_base::TargetBase;
use ffdec_lib::graph::item_arena::{ItemArena, ItemId, copied_items, live_items};
use ffdec_lib::graph::simple_value::SimpleValue;

#[derive(Debug)]
struct TestItem {
    base: TargetBase,
    value: i32,
}

impl TestItem {
    fn new(value: i32) -> Self {
        Self {
            base: TargetBase::default(),
            value,
        }
    }
}

impl SimpleValue for TestItem {
    fn is_simple_value(&self) -> bool {
        true
    }
}

impl GraphTargetItem for TestItem {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, self_id: ItemId) -> ItemId {
        let _ = self_id;
        ffdec_lib::graph::item_arena::alloc_current(Box::new(Self {
            base: self.base.clone(),
            value: self.value,
        }))
    }

    fn get_through_not_compilable(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(Self {
            base: self.base.clone(),
            value: self.value,
        }))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(Self {
            base: self.base.clone(),
            value: self.value,
        }))
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: fixture items are TestItem by construction"
)]
fn value_of(arena: &ItemArena, id: ItemId) -> i32 {
    arena
        .get(id)
        .as_any()
        .downcast_ref::<TestItem>()
        .expect("test item")
        .value
}

#[test]
fn alloc_get_and_ids_restart_per_arena() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(TestItem::new(1)));
    let b = arena.alloc(Box::new(TestItem::new(2)));
    assert_eq!((a.raw(), b.raw()), (0, 1));
    assert_eq!(value_of(&arena, a), 1);
    assert_eq!(value_of(&arena, b), 2);
    assert_eq!(arena.nodes_created(), 2);

    let mut fresh = ItemArena::new();
    let c = fresh.alloc(Box::new(TestItem::new(3)));
    assert_eq!(c.raw(), 0);
}

#[test]
fn share_returns_same_id_without_copying() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(TestItem::new(7)));
    let before = copied_items();
    assert_eq!(arena.share(a), a);
    assert_eq!(arena.len(), 1);
    assert_eq!(copied_items(), before);
}

#[test]
fn copy_subtree_allocates_fresh_counted_id() {
    let mut arena = ItemArena::new();
    let a = arena.alloc(Box::new(TestItem::new(9)));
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
        arena.alloc(Box::new(TestItem::new(1)));
        arena.alloc(Box::new(TestItem::new(2)));
        assert_eq!(live_items(), before + 2);
    }
    assert_eq!(live_items(), before);
}

/// Builds a small translate-stack unit and renders its
/// output block (determinism fixture for part (e)).
fn build_and_render() -> String {
    use ffdec_lib::graph::item_arena::alloc_current;
    use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
    use ffdec_lib::graph::model::local_data::LocalData;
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
            ffdec_lib::graph::unit_arena::must_rc(*id)
                .tokens(&LocalData::empty())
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
            let (arena, _guard) = ffdec_lib::graph::unit_arena::open_unit();
            for _ in 0..3 {
                arena.borrow_mut().alloc(Box::new(TestItem::new(1)));
            }
            // Same trip the print budget raises mid-unit
            // (target_base check_print_budget); the guard
            // discipline under unwind is what is asserted.
            panic!("printGraph work budget exceeded.");
        });
        assert!(result.is_err());
        assert_eq!(live_items(), before);
        let (arena, _guard) = ffdec_lib::graph::unit_arena::open_unit();
        let id = arena.borrow_mut().alloc(Box::new(TestItem::new(9)));
        assert_eq!(id.raw(), 0);
    });
    worker.join().expect("panic-safety worker");
}
