// SPDX-License-Identifier: LGPL-3.0-or-later
//! Alchemy package behaviors.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::exceptions::avm2_range_error_exception::Avm2RangeErrorException;
use ffdec_lib::flash::abc::avm2::instructions::alchemy_type_ins::is_alchemy_type;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item;
use ffdec_lib::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn alchemy_load_store_translate() {
    assert!(is_alchemy_type(avm2_instructions::Li8));
    assert!(is_alchemy_type(avm2_instructions::Sxi16));
    assert!(!is_alchemy_type(avm2_instructions::Add));

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(4)));
    fx.translate(avm2_instructions::Li8, Vec::new());
    let popped = fx.stack.pop().expect("li8 pushes load item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<AlchemyLoadAvm2Item>()
        .expect("alchemy load item");
    assert_eq!(item.type_name, "i");
    assert_eq!(item.size, 8);

    // Sf32: value then offset on the stack; item queued.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(7))); // value
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(4))); // offset
    fx.translate(avm2_instructions::Sf32, Vec::new());
    assert!(
        fx.stack
            .output_queue
            .iter()
            .filter_map(|item| {
                item.slot_rc()
                    .as_any()
                    .downcast_ref::<AlchemyStoreAvm2Item>()
                    .map(ffdec_lib::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item::arena_copy)
            })
            .any(|item| item.type_name == "f" && item.size == 32),
        "sf32 queues a float store item"
    );
}

#[test]
fn alchemy_execute_loads_stores_and_sign_extend() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);

    // Li8 in-range: default domain memory is zeroed.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Li8, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(3.0));
    assert!(
        behavior_for(avm2_instructions::Li8)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(0.0)]);

    // Out-of-range address: RangeError #1506.
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(5000.0));
    let err = behavior_for(avm2_instructions::Li32)
        .expect("registered")
        .execute(&mut lda, &constants, &ins)
        .expect_err("range error");
    assert_eq!(err.message, "RangeError: Error #1506");
    assert_eq!(
        Avm2RangeErrorException::new(1506, true).message,
        "RangeError: Error #1506"
    );

    // Sxi8 sign-extends the low byte.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Sxi8, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(255.0));
    assert!(
        behavior_for(avm2_instructions::Sxi8)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(-1.0)]);

    // Si16 store: pops offset + value, returns true.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Si16, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(42.0));
    lda.operand_stack.push(EcmaValue::Number(2.0));
    assert!(
        behavior_for(avm2_instructions::Si16)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert!(lda.operand_stack.is_empty());
}
