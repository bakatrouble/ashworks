// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jumps package behaviors
//! (conditional-jump translate/execute/inverted).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn execute(code: i32, operands: Vec<EcmaValue>) -> Option<i64> {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, code, vec![5]);
    let mut lda = LocalDataArea::new();
    lda.operand_stack = operands;
    match behavior_for(code) {
        Some(behavior) => match behavior.execute(&mut lda, &constants, &ins) {
            Ok(_) => lda.jump,
            Err(_) => None,
        },
        None => None,
    }
}

#[test]
fn jump_and_lookupswitch_behaviors() {
    // Jump always sets the target (address 0 + offset 5 +
    // instruction length).
    assert!(execute(avm2_instructions::Jump, Vec::new()).is_some());

    // LookupSwitch: no execute override (false, no jump),
    // translate is a no-op, stack pop count 1.
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::LookupSwitch, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(1.0));
    assert!(
        !behavior_for(avm2_instructions::LookupSwitch)
            .unwrap()
            .execute(&mut lda, &constants, &ins)
            .unwrap()
    );
    assert_eq!(lda.jump, None);
    assert_eq!(
        behavior_for(avm2_instructions::LookupSwitch)
            .unwrap()
            .stack_pop_count(&ins, None),
        1
    );
}

#[test]
fn conditional_jump_translate_and_execute() {
    // IfEq translate pushes Eq; execute jumps on equal.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::IfEq, vec![5]);
    assert_eq!(fx.pop_rendered(), "1 == 2");
    assert!(
        execute(
            avm2_instructions::IfEq,
            vec![EcmaValue::Number(1.0), EcmaValue::Number(2.0)]
        )
        .is_none()
    );
    assert!(
        execute(
            avm2_instructions::IfEq,
            vec![EcmaValue::Number(2.0), EcmaValue::Number(2.0)]
        )
        .is_some()
    );

    // IfGe translate pushes Ge; execute jumps when >=.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(3)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::IfGe, vec![5]);
    assert_eq!(fx.pop_rendered(), "3 >= 2");
    assert!(
        execute(
            avm2_instructions::IfGe,
            vec![EcmaValue::Number(3.0), EcmaValue::Number(2.0)]
        )
        .is_some()
    );
    assert!(
        execute(
            avm2_instructions::IfGe,
            vec![EcmaValue::Number(1.0), EcmaValue::Number(2.0)]
        )
        .is_none()
    );

    // IfTrue translate is a no-op upstream; execute jumps
    // on truthy.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::IfTrue, vec![5]);
    assert_eq!(fx.pop_rendered(), "1");
    assert!(execute(avm2_instructions::IfTrue, vec![EcmaValue::Bool(true)]).is_some());
    assert!(execute(avm2_instructions::IfTrue, vec![EcmaValue::Bool(false)]).is_none());

    // IfFalse translate inverts the popped condition.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::IfFalse, vec![5]);
    assert_eq!(fx.pop_rendered(), "!1");
    assert!(execute(avm2_instructions::IfFalse, vec![EcmaValue::Bool(false)]).is_some());
}

#[test]
fn if_type_inverted_translate() {
    use ffdec_lib::flash::abc::avm2::instructions::if_type_ins::{IfTypeIns, is_if_type};
    use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::InsTranslateCtx;
    use std::cell::RefCell;

    assert!(is_if_type(avm2_instructions::IfEq));
    assert!(is_if_type(avm2_instructions::Jump));
    assert!(!is_if_type(avm2_instructions::LookupSwitch));

    // Inverted IfEq pushes Neq.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    let ins = Rc::new(Avm2Instruction::new_with_code(
        0,
        avm2_instructions::IfEq,
        vec![5],
    ));
    let behavior = &ffdec_lib::flash::abc::avm2::instructions::jumps::if_eq_ins::IfEqIns;
    let mut ctx = InsTranslateCtx {
        local_data: &mut fx.local_data,
        stack: &mut fx.stack,
        ins,
        output: &mut fx.output,
        path: "test",
        line_start_instruction: None,
        local_regs: &mut fx.local_regs,
        local_reg_types: &mut fx.local_reg_types,
        scope_stack: &mut fx.scope_stack,
        local_scope_stack: &mut fx.local_scope_stack,
        method_body: None,
        is_static: false,
        ip: 0,
        max_temp_index: &mut fx.max_temp_index,
        set_local_pos_to_get_local_pos: Rc::new(RefCell::new(
            ffdec_lib::graph::fast_hasher::fast_hash_map(),
        )),
        bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
        this_has_default_to_primitive: false,
        local_reg_assignment_ips: &mut fx.local_reg_assignment_ips,
        code: None,
    };
    IfTypeIns::translate_inverted(behavior, &mut ctx);
    assert_eq!(fx.pop_rendered(), "1 != 2");
}
