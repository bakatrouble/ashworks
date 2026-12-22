// SPDX-License-Identifier: LGPL-3.0-or-later
//! Other/ package root behaviors
//! (SetProperty/SetSlot land in 6d-12).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use ffdec_lib::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use ffdec_lib::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn noop_execute_instructions() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    for code in [
        avm2_instructions::Bkpt,
        avm2_instructions::BkptLine,
        avm2_instructions::Label,
        avm2_instructions::Nop,
        avm2_instructions::Timestamp,
    ] {
        let ins = Avm2Instruction::new_with_code(0, code, Vec::new());
        let mut lda = LocalDataArea::new();
        assert!(
            behavior_for(code)
                .expect("registered")
                .execute(&mut lda, &constants, &ins)
                .expect("execute ok"),
            "noop-family execute returns true"
        );
    }
}

#[test]
fn property_family_translate() {
    // GetProperty on a plain object pushes the item with
    // UNKNOWN resolved type (no AbcIndexing in the port).
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8)));
    fx.translate(avm2_instructions::GetProperty, vec![1]);
    let popped = fx.stack.pop().expect("getproperty pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .expect("get property item");
    assert!(
        item.type_item
            .and_then(|ty_id| {
                ffdec_lib::graph::item_arena::with_item(ty_id, |i| {
                    i.as_any()
                        .downcast_ref::<TypeItem>()
                        .map(ffdec_lib::graph::type_item::TypeItem::arena_copy)
                })
                .unwrap_or_default()
            })
            .is_some_and(|ty| ty.type_eq(&TypeItem::unknown()))
    );

    // GetLex pushes a lex item.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::GetLex, vec![1]);
    let popped = fx.stack.pop().expect("getlex pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<GetLexAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // FindProperty pushes its item.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::FindProperty, vec![1]);
    let popped = fx.stack.pop().expect("findproperty pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<FindPropertyAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // GetGlobalScope pushes Global.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::GetGlobalScope, Vec::new());
    let popped = fx.stack.pop().expect("getglobalscope pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<GlobalAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn slot_and_hasnext2_translate() {
    // GetSlot on a non-activation object: UNBOUNDED type.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8)));
    fx.translate(avm2_instructions::GetSlot, vec![3]);
    let popped = fx.stack.pop().expect("getslot pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<GetSlotAvm2Item>()
        .expect("get slot item");
    assert_eq!(item.slot_index, 3);
    assert!(item.slot_type.is_some());

    // HasNext2 builds LocalReg operands from localRegs.
    let mut fx = Fixture::new();
    fx.local_regs
        .insert(1, ffdec_lib::graph::item_arena::alloc_current(int_item(9)));
    fx.translate(avm2_instructions::HasNext2, vec![1, 2]);
    let popped = fx.stack.pop().expect("hasnext2 pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<HasNextAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn set_property_and_set_slot_translate() {
    // Plain setproperty: obj + value on stack, multiname
    // operand 1. Result lands in the output queue.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // obj
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5))); // value
    fx.translate(avm2_instructions::SetProperty, vec![1]);
    assert!(
        fx.stack.output_queue.iter().any(|item| item
            .slot_rc()
            .as_any()
            .downcast_ref::<SetPropertyAvm2Item>()
            .is_some()),
        "setproperty queues its item"
    );

    // InitProperty uses the init=true path.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::InitProperty, vec![1]);
    assert!(
        fx.stack.output_queue.iter().any(|item| item
            .slot_rc()
            .as_any()
            .downcast_ref::<InitPropertyAvm2Item>()
            .is_some()),
        "initproperty queues its item"
    );

    // Setslot: obj + value, slot operand 3.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // obj
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5))); // value
    fx.translate(avm2_instructions::SetSlot, vec![3]);
    assert!(
        fx.stack
            .output_queue
            .iter()
            .filter_map(|item| {
                item.slot_rc()
                    .as_any()
                    .downcast_ref::<SetSlotAvm2Item>()
                    .map(ffdec_lib::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item::arena_copy)
            })
            .any(|item| item.slot_index == 3),
        "setslot queues its item with the slot index"
    );

    // SetGlobalSlot: only the value is on the stack.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::SetGlobalSlot, vec![2]);
    assert!(
        fx.stack
            .output_queue
            .iter()
            .filter_map(|item| {
                item.slot_rc()
                    .as_any()
                    .downcast_ref::<SetSlotAvm2Item>()
                    .map(ffdec_lib::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item::arena_copy)
            })
            .any(|item| item.slot_index == 2),
        "setglobalslot queues its item"
    );
}

#[test]
fn throw_and_return_execute_and_translate() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());

    // Throw execute raises with the popped string.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Throw, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Str("boom".to_string()));
    let err = behavior_for(avm2_instructions::Throw)
        .expect("registered")
        .execute(&mut lda, &constants, &ins)
        .expect_err("throw raises");
    assert_eq!(err.message, "boom");

    // ReturnValue execute stores the return value.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::ReturnValue, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(5.0));
    assert!(
        behavior_for(avm2_instructions::ReturnValue)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.return_value, Some(EcmaValue::Number(5.0)));

    // ReturnValue translate queues the item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::ReturnValue, Vec::new());
    assert!(
        fx.stack.output_queue.iter().any(|item| item
            .slot_rc()
            .as_any()
            .downcast_ref::<ReturnValueAvm2Item>()
            .is_some()),
        "returnvalue queues its item"
    );
}
