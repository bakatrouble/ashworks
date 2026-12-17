// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6d-4 tests: types package behaviors, simple
//! localregs, SetTypeIns helpers.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn type_convert_translate_and_execute() {
    let mut fx = Fixture::new();
    fx.stack
        .push(Box::new(StringAvm2Item::new(None, None, "x".to_string())));
    fx.translate(avm2_instructions::ConvertI, Vec::new());
    assert_eq!(fx.pop_rendered(), "int(\"x\")");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.translate(avm2_instructions::CoerceS, Vec::new());
    // Coerce String never displays (upstream bug).
    assert_eq!(fx.pop_rendered(), "5");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.translate(avm2_instructions::ConvertO, Vec::new());
    assert_eq!(fx.pop_rendered(), "Object(5)");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(1));
    fx.stack.push(int_item(2));
    fx.translate(avm2_instructions::InstanceOf, Vec::new());
    assert_eq!(fx.pop_rendered(), "1 instanceof 2");

    let mut fx = Fixture::new();
    fx.stack.push(int_item(5));
    fx.translate(avm2_instructions::TypeOf, Vec::new());
    assert_eq!(fx.pop_rendered(), "typeof 5");

    // Executes.
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::ConvertI, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Str("42".to_string()));
    assert!(
        behavior_for(avm2_instructions::ConvertI)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(42.0)]);

    // CoerceO execute: undefined becomes null.
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Undefined);
    assert!(
        behavior_for(avm2_instructions::CoerceO)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Null]);

    // ConvertO execute peeks and throws TypeError on null.
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Null);
    let err = behavior_for(avm2_instructions::ConvertO)
        .unwrap()
        .execute(&mut lda, &constants, &ins);
    assert!(err.is_err());
    assert_eq!(lda.operand_stack, vec![EcmaValue::Null]);

    // TypeOf execute.
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Bool(true));
    assert!(
        behavior_for(avm2_instructions::TypeOf)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(
        lda.operand_stack,
        vec![EcmaValue::Str("boolean".to_string())]
    );
}

#[test]
fn inc_dec_local_and_kill() {
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::IncLocal, vec![3]);
    fx.stack.finish_block(&mut fx.output);
    // IncLocal with no stack top and no localRegs entry emits to output via connected queue; finish may hold it in stack queue.
    assert!(fx.stack.is_empty());

    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::IncLocal, vec![2]);
    let mut lda = LocalDataArea::new();
    lda.local_registers.insert(2, EcmaValue::Number(5.0));
    assert!(
        behavior_for(avm2_instructions::IncLocal)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    // Upstream bug: inclocal execute subtracts.
    assert_eq!(lda.local_registers.get(&2), Some(&EcmaValue::Number(4.0)));

    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::Kill, vec![1]);
    assert!(fx.stack.is_empty());
}

#[test]
fn set_type_coerce_helpers() {
    use ffdec_lib::flash::abc::avm2::instructions::set_type_ins::{
        get_number_type, handle_set_coerce,
    };
    use ffdec_lib::graph::type_item::TypeItem;

    let abc_rc = Rc::new(make_abc());
    let _ = &abc_rc;

    // ConvertI value coerced to int stays wrapped (inside is String-typed? int item inside is int -> not unbounded, keep).
    let value: Box<dyn GraphTargetItem> = Box::new(
        ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item::new(
            None,
            None,
            int_item(5),
            Box::new(TypeItem::int()),
        ),
    );
    let number_type = get_number_type(value.as_ref());
    assert_eq!(
        number_type
            .as_any()
            .downcast_ref::<TypeItem>()
            .map(|t| t.type_eq(&TypeItem::int())),
        Some(true)
    );

    // Non-convert value passes through.
    let kept = handle_set_coerce(int_item(5), Some(Box::new(TypeItem::int())));
    assert_eq!(kept.get_result(), Some(EcmaValue::Number(5.0)));

    // Null type returns value unchanged.
    let kept = handle_set_coerce(int_item(5), None);
    assert_eq!(kept.get_result(), Some(EcmaValue::Number(5.0)));
}
