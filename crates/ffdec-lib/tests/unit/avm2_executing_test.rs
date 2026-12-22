// SPDX-License-Identifier: LGPL-3.0-or-later
//! Executing (call) package behaviors.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn call_translate_pushes_call_item() {
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(9))); // function
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // receiver
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1))); // arg
    fx.translate(avm2_instructions::Call, vec![1]);
    let popped = fx.stack.pop().expect("call pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<CallAvm2Item>()
        .expect("call item");
    assert_eq!(item.arguments.len(), 1);
}

#[test]
fn call_method_and_call_super_translate() {
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // receiver
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1))); // arg
    fx.translate(avm2_instructions::CallMethod, vec![0, 1]);
    let popped = fx.stack.pop().expect("callmethod pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<CallMethodAvm2Item>()
        .expect("call method item");
    assert_eq!(item.arguments.len(), 1);

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // receiver
    fx.translate(avm2_instructions::CallSuper, vec![1, 0]);
    let popped = fx.stack.pop().expect("callsuper pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<CallSuperAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn call_property_and_void_translate() {
    // CallProperty (multiname 1 = QName "myProp", static
    // QName needs no runtime pops) pushes the item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // object
    fx.translate(avm2_instructions::CallProperty, vec![1, 0]);
    let popped = fx.stack.pop().expect("callproperty pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<CallPropertyAvm2Item>()
        .expect("call property item");
    assert!(!item.is_void);

    // CallPropVoid goes to the output queue with is_void.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(8))); // object
    fx.translate(avm2_instructions::CallPropVoid, vec![1, 0]);
    assert!(
        fx.stack
            .output_queue
            .iter()
            .filter_map(|item| {
                item.slot_rc()
                    .as_any()
                    .downcast_ref::<CallPropertyAvm2Item>()
                    .map(ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item::arena_copy)
            })
            .any(|item| item.is_void),
        "callpropvoid queues a void call item"
    );

    // Stack pop count: args + 1 + runtime multiname pops.
    let abc = make_abc();
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::CallProperty, vec![1, 2]);
    assert_eq!(
        behavior_for(avm2_instructions::CallProperty)
            .expect("registered")
            .stack_pop_count(&ins, Some(&abc)),
        3
    );
}

#[test]
fn call_execute_pops_operands() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);

    // Call: Java pops args/receiver/function, pushes
    // NotCompileTime.INSTANCE, returns true
    // (CallIns.java:59-76; NCT unification).
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Call, vec![1]);
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(9.0));
    lda.operand_stack.push(EcmaValue::Number(8.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    let executed = behavior_for(avm2_instructions::Call)
        .expect("registered")
        .execute(&mut lda, &constants, &ins)
        .expect("execute ok");
    assert!(executed);
    assert_eq!(lda.operand_stack.len(), 1);
    assert!(matches!(
        lda.operand_stack.last(),
        Some(EcmaValue::NotCompileTime(_))
    ));

    // CallPropVoid executes fully (pushes nothing in
    // Java) and pops args + object.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::CallPropVoid, vec![1, 1]);
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(8.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    let executed = behavior_for(avm2_instructions::CallPropVoid)
        .expect("registered")
        .execute(&mut lda, &constants, &ins)
        .expect("execute ok");
    assert!(executed);
    assert!(lda.operand_stack.is_empty());
}
