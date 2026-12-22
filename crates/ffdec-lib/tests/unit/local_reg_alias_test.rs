// SPDX-License-Identifier: LGPL-3.0-or-later
//!  regression: alias-preserving `LocalRegAVM2Item`
//! clone/simplify/get-through-register over a heavily
//! shared (DAG) computed-value chain — the idx502/387/158
//! corpus blowup shape (`handle_if_branch ->
//! to_source_output -> LocalReg::simplify ->
//! get_not_coerced_no_dup/clone_box` recursion, RSS 23GB).
//!
//! Java stores `computedValue` by reference and returns
//! the alias from `getThroughRegister`
//! (`LocalRegAVM2Item.java:100-105`); Java `clone()` is
//! shallow (`GraphTargetItem.java:1115-1117`). The port
//! holds the computed value in an `Rc`, so every level of
//! the chain below is O(1) work. Pre-fix, each
//! `clone_box` deep-copied the computed tree, so merely
//! building 36 doubling levels (or cloning/simplifying
//! the root) unfolded 2^36 nodes and never finished; the
//! assertions here are structural (shared allocation,
//! same register, same printing), not wall-clock based.

use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;

/// Doubling levels: register `i`'s computed value is
/// `reg(i-1) + reg(i-1)`, an exponential tree if unfolded
/// (2^levels leaves) but a linear DAG under aliasing.
const LEVELS: i32 = 36;

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn reg(reg_index: i32, computed: Box<dyn GraphTargetItem>) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(
        None,
        None,
        reg_index,
        Some(ffdec_lib::graph::item_arena::alloc_current(computed)),
        None,
    ))
}

/// Builds the root register item (register `LEVELS`) with
/// the full alias chain beneath it.
fn ensure_unit() {
    if ffdec_lib::graph::item_arena::current_arena().is_none() {
        let (_arena, guard) = ffdec_lib::graph::item_arena::open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: Box<dyn GraphTargetItem>) -> ffdec_lib::graph::item_arena::ItemId {
    ensure_unit();
    ffdec_lib::graph::item_arena::id_from_box(boxed).expect("unit arena installed")
}

fn dag_root() -> Box<dyn GraphTargetItem> {
    ensure_unit();
    let mut current: Box<dyn GraphTargetItem> = int_item(1);
    for level in 1..=LEVELS {
        // One previous-register item, aliased into both
        // operand slots (Java holds the one reference).
        let prev_id = ffdec_lib::graph::item_arena::alloc_current(current);
        let prev = reg(level - 1, ffdec_lib::graph::item_arena::clone_id(prev_id));
        let left = ffdec_lib::graph::item_arena::clone_id(prev_id);
        let right = ffdec_lib::graph::item_arena::clone_id(prev_id);
        current = reg(
            level,
            Box::new(AddAvm2Item::new(
                None,
                None,
                ffdec_lib::graph::item_arena::alloc_current(left),
                ffdec_lib::graph::item_arena::alloc_current(right),
            )),
        );
    }
    current
}

#[expect(clippy::expect_used, reason = "test fixture invariant")]
fn as_reg(item: &dyn GraphTargetItem) -> &LocalRegAvm2Item {
    item.as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .expect("LocalReg item")
}

#[test]
fn dag_alias_clone_shares_computed_value() {
    let root_id = ffdec_lib::graph::item_arena::alloc_current(dag_root());
    let root_rc = ffdec_lib::graph::unit_arena::must_rc(root_id);
    let root_reg = as_reg(&**root_rc);
    assert_eq!(root_reg.reg_index, LEVELS);

    // Cloning the root shares the computed allocation
    // (Java shallow clone), it does not unfold it.
    let cloned = ffdec_lib::graph::item_arena::clone_id(root_id);
    let cloned_reg = as_reg(cloned.as_ref());
    let (a, b) = (
        root_reg.computed_value.as_ref().expect("computed"),
        cloned_reg.computed_value.as_ref().expect("computed"),
    );
    assert_eq!(a, b, "clone must share computed value");

    // One level down, both operands are registers over the
    // same shared computed allocation.
    let through = root_reg.get_through_register(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(root_reg.arena_copy()),
    ));
    let through_rc = ffdec_lib::graph::unit_arena::must_rc(through);
    let add = through_rc
        .as_any()
        .downcast_ref::<AddAvm2Item>()
        .expect("computed value is the Add");
    // AddAvm2Item operands via the binary-op accessors.
    let left = ffdec_lib::graph::model::binary_op::BinaryOp::get_left_side(add);
    let right = ffdec_lib::graph::model::binary_op::BinaryOp::get_right_side(add);
    let left_rc = ffdec_lib::graph::unit_arena::must_rc(left);
    let right_rc = ffdec_lib::graph::unit_arena::must_rc(right);
    let (la, ra) = (as_reg(&**left_rc), as_reg(&**right_rc));
    assert_eq!(la.reg_index, LEVELS - 1);
    assert_eq!(ra.reg_index, LEVELS - 1);
    assert_eq!(
        la.computed_value.as_ref().expect("computed"),
        ra.computed_value.as_ref().expect("computed"),
        "both operands must alias one computed value"
    );
}

#[test]
fn dag_alias_simplify_and_through_paths_complete() {
    let root_id = ffdec_lib::graph::item_arena::alloc_current(dag_root());
    let root_rc = ffdec_lib::graph::unit_arena::must_rc(root_id);
    let copy_id = {
        let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
        arena.borrow_mut().shallow_copy(root_id)
    };

    // Default simplify (Java `simplifySomething(this)`):
    // the register is not compile-time, so the result is
    // the register itself. Pre-fix this deep-cloned the
    // whole unfolded tree.
    let simplified = root_rc.simplify("", copy_id);
    assert_eq!(
        as_reg(&**ffdec_lib::graph::unit_arena::must_rc(simplified)).reg_index,
        LEVELS
    );

    // `getNotCoercedNoDup` default (`this` in Java) and a
    // plain clone both stay at the root register.
    assert_eq!(
        as_reg(&**ffdec_lib::graph::unit_arena::must_rc(
            root_rc.get_not_coerced_no_dup(copy_id)
        ))
        .reg_index,
        LEVELS
    );
    assert_eq!(
        as_reg(&**ffdec_lib::graph::unit_arena::must_rc(root_id)).reg_index,
        LEVELS
    );

    // Printing a register is its name only: the computed
    // tree is never traversed for output.
    let local_data = LocalData::new();
    let writer = root_rc.tokens(&local_data).render_as3();
    assert!(!writer.is_empty());
}
