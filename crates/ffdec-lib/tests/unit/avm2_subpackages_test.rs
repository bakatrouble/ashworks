// SPDX-License-Identifier: LGPL-3.0-or-later
//! Other/ subpackages
//! (deprecated/floatsupport/decimalsupport/unknown).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::avm2_runtime::Avm2Runtime;
use ffdec_lib::flash::abc::avm2::avm2_runtime_info::Avm2RuntimeInfo;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use ffdec_lib::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn deprecated_coerce_execute() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);

    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::CoerceI, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(3.7));
    assert!(
        behavior_for(avm2_instructions::CoerceI)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(3.0)]);

    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::CoerceB, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Str(String::new()));
    assert!(
        behavior_for(avm2_instructions::CoerceB)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(false)]);
}

#[test]
fn float_and_decimal_translate() {
    // ConvertF translate pushes a Convert item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::ConvertF, Vec::new());
    let popped = fx.stack.pop().expect("convert_f pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<ConvertAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // AddP translate pushes an Add item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::AddP, vec![0]);
    let popped = fx.stack.pop().expect("add_p pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<AddAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // PushDecimal translate pushes a DecimalValue item.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::PushDecimal, vec![1]);
    let popped = fx.stack.pop().expect("pushdecimal pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<DecimalValueAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn unknown_verify_rejects_adobe_flash_only() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::AbsJump, Vec::new());
    let behavior = behavior_for(avm2_instructions::AbsJump).expect("registered");

    // Unknown runtime: default verify passes (no
    // operands to check).
    let lda = LocalDataArea::new();
    assert!(behavior.verify(&lda, &constants, &ins).is_ok());

    // Adobe Flash runtime: illegal opcode error.
    let mut lda = LocalDataArea::new();
    lda.runtime_info = Some(Avm2RuntimeInfo::new(Avm2Runtime::AdobeFlash, 0, false));
    let err = behavior
        .verify(&lda, &constants, &ins)
        .expect_err("adobe flash rejects unknown opcode");
    assert_eq!(err.code, 1011);

    // AddD concrete counts.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::AddD, Vec::new());
    let add_d = behavior_for(avm2_instructions::AddD).expect("registered");
    assert_eq!(add_d.stack_pop_count(&ins, None), 2);
    assert_eq!(add_d.stack_push_count(&ins, None), 1);
}
