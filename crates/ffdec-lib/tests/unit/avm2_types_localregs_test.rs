// SPDX-License-Identifier: LGPL-3.0-or-later
//! Types package behaviors, simple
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
        .push(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            StringAvm2Item::new(None, None, "x".to_string()),
        )));
    fx.translate(avm2_instructions::ConvertI, Vec::new());
    assert_eq!(fx.pop_rendered(), "int(\"x\")");

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::CoerceS, Vec::new());
    // Coerce String never displays (upstream bug).
    assert_eq!(fx.pop_rendered(), "5");

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::ConvertO, Vec::new());
    assert_eq!(fx.pop_rendered(), "Object(5)");

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::InstanceOf, Vec::new());
    assert_eq!(fx.pop_rendered(), "1 instanceof 2");

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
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
            ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::int())),
        ),
    );
    let number_type = get_number_type(ffdec_lib::graph::item_arena::alloc_current(value));
    let number_type_rc = ffdec_lib::graph::unit_arena::must_rc(number_type);
    assert_eq!(
        number_type_rc
            .as_any()
            .downcast_ref::<TypeItem>()
            .map(|t| t.type_eq(&TypeItem::int())),
        Some(true)
    );

    // Non-convert value passes through.
    let kept = handle_set_coerce(
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(kept, |item| item.get_result()).flatten(),
        Some(EcmaValue::Number(5.0))
    );

    // Null type returns value unchanged.
    let kept = handle_set_coerce(
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        None,
    );
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(kept, |item| item.get_result()).flatten(),
        Some(EcmaValue::Number(5.0))
    );
}

#[test]
fn setlocal_getlocal_roundtrip_and_reg0_this() {
    use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;

    // SetLocal1 stores the value and emits a SetLocal item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.translate(avm2_instructions::SetLocal1, Vec::new());
    assert!(fx.local_regs.contains_key(&1));
    // With no connected output wired, the SetLocal item
    // sits in the stack output queue (its render is the
    // assignment text).
    assert!(
        fx.stack
            .output_queue
            .iter()
            .filter_map(|item| {
                item.slot_rc()
                    .as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .map(ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
            })
            .any(|sl| sl.reg_index == 1),
        "SetLocal1 queues a SetLocal item for register 1"
    );

    // GetLocal0 with no computed value yields `this`.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::GetLocal0, Vec::new());
    let popped = fx.stack.pop().expect("getlocal0 pushes this");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<ThisAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // Plain GetLocal (register operand) pushes a LocalReg
    // item for that register when no splice applies.
    let mut fx = Fixture::new();
    fx.local_regs
        .insert(3, ffdec_lib::graph::item_arena::alloc_current(int_item(9)));
    fx.translate(avm2_instructions::GetLocal, vec![3]);
    let popped = fx.stack.pop().expect("getlocal pushes value");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let view = popped_rc
        .as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .expect("plain getlocal pushes LocalReg item");
    assert_eq!(view.reg_index, 3);
}

#[test]
fn setlocal_compound_assignment_marking() {
    use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;

    let mut fx = Fixture::new();
    fx.local_regs.insert(
        1,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
    );
    fx.translate(avm2_instructions::GetLocal1, Vec::new());
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::Add, Vec::new());
    fx.translate(avm2_instructions::SetLocal1, Vec::new());
    let found: Vec<(bool, Option<String>)> = fx
        .stack
        .output_queue
        .iter()
        .filter_map(|item| {
            item.slot_rc()
                .as_any()
                .downcast_ref::<SetLocalAvm2Item>()
                .map(ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item::arena_copy)
        })
        .map(|sl| (sl.compound_value.is_some(), sl.compound_operator.clone()))
        .collect();
    assert_eq!(found, vec![(true, Some("+".to_string()))]);
}

#[test]
fn getlocal_inc_local_tail_splices_to_preincrement() {
    use ffdec_lib::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
    use ffdec_lib::graph::type_item::TypeItem;

    // Seed the flushed-output precondition directly: the
    // fixture stack has no connected output, so
    // finishBlock cannot flush the IncLocal item itself.
    let mut fx = Fixture::new();
    fx.local_regs
        .insert(1, ffdec_lib::graph::item_arena::alloc_current(int_item(5)));
    fx.output
        .push(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IncLocalAvm2Item::new(
                None,
                None,
                1,
                Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
                    TypeItem::number(),
                ))),
            ),
        )));
    fx.translate(avm2_instructions::GetLocal1, Vec::new());
    let popped = fx.stack.pop().expect("getlocal pushes value");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<PreIncrementAvm2Item>()
            .is_some())
        .unwrap_or_default(),
        "IncLocal tail splices getlocal into pre-increment"
    );
}
