// SPDX-License-Identifier: LGPL-3.0-or-later
//! bitwise_comparison_stack_execute split from
//! avm2_ins_behavior_test for the 400-line layout
//! gate (lead fix, FLEX-248 gate).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;

use crate::avm2_property_fixture::make_abc;

#[test]
fn bitwise_comparison_stack_execute() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    // Executes.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::BitAnd, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(5.0));
    lda.operand_stack.push(EcmaValue::Number(3.0));
    assert!(
        behavior_for(avm2_instructions::BitAnd)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(1.0)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(-1.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(
        behavior_for(avm2_instructions::URShift)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(2_147_483_647.0)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Str("1".to_string()));
    assert!(
        behavior_for(avm2_instructions::Equals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(true)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    lda.operand_stack.push(EcmaValue::Str("1".to_string()));
    assert!(
        behavior_for(avm2_instructions::StrictEquals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(false)]);

    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(f64::NAN));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(
        behavior_for(avm2_instructions::GreaterEquals)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Bool(false)]);

    // PushInt execute uses getParam.
    let push_int = Avm2Instruction::new_with_code(0, avm2_instructions::PushInt, vec![0]);
    let mut lda = LocalDataArea::new();
    assert!(
        behavior_for(avm2_instructions::PushInt)
            .unwrap()
            .execute(&mut lda, &constants, &push_int)
            .unwrap()
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(0.0)]);

    assert!(ffdec_lib::flash::abc::avm2::instructions::stack::push_integer_type_ins::is_push_integer_type(avm2_instructions::PushInt));
    assert!(!ffdec_lib::flash::abc::avm2::instructions::stack::push_integer_type_ins::is_push_integer_type(avm2_instructions::PushString));
}
