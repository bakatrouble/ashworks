// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construction package behaviors.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use ffdec_lib::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::pop_item::PopItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn str_item(value: &str) -> Box<dyn GraphTargetItem> {
    Box::new(StringAvm2Item::new(None, None, value.to_string()))
}

#[test]
fn construct_and_construct_super_translate() {
    // Construct with 2 args pushes a Construct item.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(9)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::Construct, vec![2]);
    let popped = fx.stack.pop().expect("construct pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<ConstructAvm2Item>()
        .expect("construct item");
    assert_eq!(item.args.len(), 2);

    // ConstructSuper goes to the output queue, not stack.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(9)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::ConstructSuper, vec![1]);
    assert!(
        fx.stack.output_queue.iter().any(|item| item
            .slot_rc()
            .as_any()
            .downcast_ref::<ConstructSuperAvm2Item>()
            .is_some()),
        "constructsuper queues its item"
    );
    assert!(fx.stack.is_empty());
}

#[test]
fn new_array_object_activation_function_translate() {
    // NewArray with 2 values.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(2)));
    fx.translate(avm2_instructions::NewArray, vec![2]);
    let popped = fx.stack.pop().expect("newarray pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<NewArrayAvm2Item>()
        .expect("new array item");
    assert_eq!(item.values.len(), 2);

    // NewArray PopItem guard: pushes Null instead.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            PopItem::new(None, None, None),
        )));
    fx.translate(avm2_instructions::NewArray, vec![1]);
    let popped = fx.stack.pop().expect("guard pushes null");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<NullAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // NewObject with one name/value pair.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(str_item("k")));
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(7)));
    fx.translate(avm2_instructions::NewObject, vec![1]);
    let popped = fx.stack.pop().expect("newobject pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<NewObjectAvm2Item>()
        .expect("new object item");
    assert_eq!(item.pairs.len(), 1);

    // NewActivation pushes its item.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::NewActivation, Vec::new());
    let popped = fx.stack.pop().expect("newactivation pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<NewActivationAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // NewFunction carries the method index operand.
    let mut fx = Fixture::new();
    fx.translate(avm2_instructions::NewFunction, vec![4]);
    let popped = fx.stack.pop().expect("newfunction pushes item");
    let popped_rc = ffdec_lib::graph::unit_arena::must_rc(popped);
    let item = popped_rc
        .as_any()
        .downcast_ref::<NewFunctionAvm2Item>()
        .expect("new function item");
    assert_eq!(item.method_index, 4);
}

#[test]
fn newcatch_translate_uses_method_body_exceptions() {
    use ash_abc_core::structured::{Exception, MethodBody};
    use ffdec_lib::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;

    let mut fx = Fixture::new();
    let body = Rc::new(MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![Exception {
            from_offset: 1,
            to_offset: 2,
            target_offset: 3,
            type_name: 4,
            variable_name: 5,
        }],
        traits: Vec::new(),
    });
    let ins = Rc::new(Avm2Instruction::new_with_code(
        0,
        avm2_instructions::NewCatch,
        vec![0],
    ));
    let behavior = behavior_for(avm2_instructions::NewCatch).expect("newcatch registered");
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
        method_body: Some(body),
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
    behavior.translate(&mut ctx);
    let popped = fx.stack.pop().expect("newcatch pushes exception item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<ExceptionAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );
}

#[test]
fn construct_execute_pops_operands() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::Construct, vec![1]);
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(9.0));
    lda.operand_stack.push(EcmaValue::Number(1.0));
    // Deferred ObjectType domain: reports not-executed
    // after popping args + object (documented).
    let executed = behavior_for(avm2_instructions::Construct)
        .expect("construct registered")
        .execute(&mut lda, &constants, &ins)
        .expect("execute ok");
    assert!(!executed);
    assert!(lda.operand_stack.is_empty());

    // ConstructSuper with argCount 0 executes (no throw
    // path upstream) and pops only the object.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::ConstructSuper, vec![0]);
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(9.0));
    let executed = behavior_for(avm2_instructions::ConstructSuper)
        .expect("constructsuper registered")
        .execute(&mut lda, &constants, &ins)
        .expect("execute ok");
    assert!(executed);
    assert!(lda.operand_stack.is_empty());
}

#[test]
fn walk_xml_collects_escape_items_through_add() {
    use ffdec_lib::flash::abc::avm2::instructions::construction::construct_ins::walk_xml;
    use ffdec_lib::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;

    let add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(EscapeXElemAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(str_item("x")),
    );
    let mut list: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    assert!(walk_xml(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(add)),
        &mut list
    ));
    assert_eq!(list.len(), 2);
}
