// SPDX-License-Identifier: LGPL-3.0-or-later
//! TranslateStack tests with expectations from
//! `TranslateStack.java` (push/pop/finishBlock/popFromOutput/
//! allowSwap semantics).

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem;
use ffdec_lib::graph::model::temporary_item::TemporaryItem;
use ffdec_lib::graph::translate_stack::TranslateStack;

fn int(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueItem::new(None, None, None, value))
}

fn connected_stack(path: Option<&str>) -> (TranslateStack, Rc<RefCell<BaseLocalDataBase>>) {
    let local = Rc::new(RefCell::new(BaseLocalDataBase::new()));
    let mut stack = TranslateStack::new(path.map(str::to_string));
    stack.set_connected_output(
        0,
        Vec::new(),
        Some(local.clone() as Rc<RefCell<dyn ffdec_lib::flash::base_local_data::BaseLocalData>>),
    );
    (stack, local)
}

fn kind(item: &dyn GraphTargetItem) -> &'static str {
    let any = item.as_any();
    if any.downcast_ref::<PushItem>().is_some() {
        "push"
    } else if any.downcast_ref::<IntegerValueItem>().is_some() {
        "int"
    } else if any.downcast_ref::<SetTemporaryItem>().is_some() {
        "settemp"
    } else if any.downcast_ref::<TemporaryItem>().is_some() {
        "temp"
    } else if any.downcast_ref::<PopItem>().is_some() {
        "pop"
    } else {
        "other"
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by the translate stack"
)]
fn kind_at(output: &[ffdec_lib::graph::item_arena::ItemId], index: usize) -> &'static str {
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
    kind(arena.borrow().get(output[index]))
}

/// Finish/move cycles on the legacy output preserve
/// values: the first finish wraps stack items as
/// PushItems; move_to_stack shares them back as
/// carriers; the second finish wraps the carriers as
/// PushItems again (output form unchanged), and the
/// values still read through.
#[test]
fn finish_move_cycles_preserve_values() {
    use ffdec_lib::flash::EcmaValue;

    let (mut stack, _local) = connected_stack(Some("t"));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int(10)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int(20)));
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.set_connected_output(0, Vec::new(), stack.local_data.clone());
    stack.finish_block(&mut output);
    assert_eq!(output.len(), 2);
    assert!(
        ffdec_lib::graph::item_arena::current_arena().is_some_and(|arena| {
            let arena = arena.borrow();
            output
                .iter()
                .all(|id| arena.get(*id).as_any().downcast_ref::<PushItem>().is_some())
        }),
        "first finish wraps stack items as pushes"
    );
    stack.move_to_stack(&mut output);
    assert!(output.is_empty(), "move_to_stack drains the segment");
    stack.set_connected_output(0, Vec::new(), stack.local_data.clone());
    stack.finish_block(&mut output);
    assert_eq!(output.len(), 2);
    assert!(
        ffdec_lib::graph::item_arena::current_arena().is_some_and(|arena| {
            let arena = arena.borrow();
            output
                .iter()
                .all(|id| arena.get(*id).as_any().downcast_ref::<PushItem>().is_some())
        }),
        "second finish wraps carriers as pushes again"
    );
    assert!(
        ffdec_lib::graph::item_arena::current_arena().is_some_and(|arena| {
            let arena = arena.borrow();
            output.iter().all(|id| {
                arena
                    .get(*id)
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(PushItem::value)
                    .is_some_and(|vid| {
                        ffdec_lib::graph::item_arena::with_item(vid, |value| {
                            value.is_shared_carrier()
                                && value.as_any().downcast_ref::<IntegerValueItem>().is_some()
                        })
                        .unwrap_or(false)
                    })
            })
        }),
        "push values are carriers still downcasting to their pointee type"
    );
    stack.move_to_stack(&mut output);
    let top = stack.pop().expect("20 present");
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(top, |item| item.get_result()).flatten(),
        Some(EcmaValue::Number(20.0))
    );
    let next = stack.pop().expect("10 present");
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(next, |item| item.get_result()).flatten(),
        Some(EcmaValue::Number(10.0))
    );
}

#[test]
fn empty_pop_with_path_returns_pop_item_and_counts() {
    // Java pop(): empty + path != null -> shared PopItem, bump.
    let mut stack = TranslateStack::new(Some("test".to_string()));
    let popped = stack.pop().expect("pop item fallback");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<PopItem>()
            .is_some())
        .unwrap_or_default()
    );
    assert_eq!(stack.empty_pop_count, 1);
    // Without a path, Java throws; Rust returns None.
    let mut plain = TranslateStack::new(None);
    assert!(plain.pop().is_none());
}

#[test]
fn finish_block_wraps_remaining_stack_as_pushes() {
    // Java finishBlock: remaining stack items re-enter output as
    // PushItems at the insertion point (before trailing exits).
    let (mut stack, _local) = connected_stack(Some("t"));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int(1)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int(2)));
    stack.add_to_output(ffdec_lib::graph::item_arena::alloc_current(int(3)));
    // add_to_output queued 3 (stack non-empty); finish via pop of
    // a push flushes queue first. Direct finish_block call:
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.set_connected_output(0, Vec::new(), stack.local_data.clone());
    stack.finish_block(&mut output);
    // isExit is false (last queued item is not an exit): items 1,2
    // become pushes at clen=0, then queued 3 appended.
    assert_eq!(output.len(), 3);
    assert_eq!(kind_at(&output, 0), "push");
    assert_eq!(kind_at(&output, 1), "push");
    assert_eq!(kind_at(&output, 2), "int");
    assert!(stack.is_empty());
}

#[test]
fn pop_from_output_creates_temporary_for_non_simple_push() {
    // Java pop(): stack empty -> moveToStack (no trailing pushes
    // here beyond the one push) -> popFromOutput converts the
    // pushed value to a SetTemporary + Temporary pair.
    let (mut stack, local) = connected_stack(Some("t"));
    if let Some(connected) = &mut stack.connected_output {
        // Non-push tail item: moveToStack finds no trailing push
        // segment, so Java reaches popFromOutput, which scans
        // back to the PushItem and temp-ifies its value.
        connected.push(ffdec_lib::ir::node::Node::from_id(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(PushItem::new(
                ffdec_lib::graph::item_arena::alloc_current(int(42)),
            ))),
        ));
        connected.push(ffdec_lib::ir::node::Node::from_id(
            ffdec_lib::graph::item_arena::alloc_current(int(9)),
        ));
    }
    let popped = stack.pop().expect("temporary from output");
    // IntegerValueItem is not simple in this port (and not a
    // temp/dup), so Java allocates temp index 1.
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<TemporaryItem>()
            .is_some())
        .unwrap_or_default()
    );
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let temp = popped_rc.as_any().downcast_ref::<TemporaryItem>().unwrap();
    assert_eq!(temp.temp_index, 1);
    assert_eq!(local.borrow().max_temp_index().get_val(), 1);
    let connected = stack.connected_output.as_ref().expect("connected");
    assert_eq!(kind(&**connected[0].slot_rc()), "settemp");
    let connected0_rc = connected[0].slot_rc();
    let set_temp = connected0_rc
        .as_any()
        .downcast_ref::<SetTemporaryItem>()
        .unwrap();
    assert_eq!(set_temp.suffix(), "push");
}

#[test]
fn allow_swap_swaps_temp_value() {
    // Java allowSwap: [SetTemporary(swap), Push(x), Push(Temporary)]
    // with empty stack -> stack gets x then the temp's value.
    let (mut stack, _local) = connected_stack(Some("t"));
    let mut output = ffdec_lib::graph::item_arena::ids_from_boxes(vec![
        Box::new(SetTemporaryItem::new(
            None,
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(int(1)),
            5,
            "swap".to_string(),
            1,
        )),
        Box::new(PushItem::new(ffdec_lib::graph::item_arena::alloc_current(
            int(2),
        ))),
        Box::new(PushItem::new(ffdec_lib::graph::item_arena::alloc_current(
            Box::new(TemporaryItem::new(
                None,
                None,
                None,
                ffdec_lib::graph::item_arena::alloc_current(int(3)),
                5,
            )),
        ))),
    ]);
    stack.allow_swap(&mut output);
    assert!(output.is_empty(), "three outputs consumed");
    assert_eq!(stack.size(), 2);
    assert_eq!(kind(&**stack.peek_rc().expect("top")), "int");
}

#[test]
fn marks_roundtrip() {
    let mut stack = TranslateStack::new(None);
    stack.set_mark("m", ffdec_lib::graph::item_arena::alloc_current(int(7)));
    let mark = stack.mark_rc("m").expect("mark present");
    assert_eq!(kind(&**mark), "int");
    assert!(stack.mark_rc("missing").is_none());
}
