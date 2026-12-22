// SPDX-License-Identifier: LGPL-3.0-or-later
//! Debug + xml package behaviors.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use ffdec_lib::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use ffdec_lib::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
use ffdec_lib::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

use crate::avm2_property_fixture::{InsFixture as Fixture, make_abc};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn debug_instructions_execute_true_translate_noop() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    for code in [
        avm2_instructions::Debug,
        avm2_instructions::DebugLine,
        avm2_instructions::DebugFile,
    ] {
        let ins = Avm2Instruction::new_with_code(0, code, Vec::new());
        let mut lda = LocalDataArea::new();
        assert!(
            behavior_for(code)
                .expect("debug registered")
                .execute(&mut lda, &constants, &ins)
                .expect("execute ok"),
            "debug execute returns true"
        );
    }

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::DebugLine, vec![3]);
    assert_eq!(fx.pop_rendered(), "1");
}

#[test]
fn xml_package_translate_and_execute() {
    // EscXElem / EscXAttr wrap the popped value.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::EscXElem, Vec::new());
    let popped = fx.stack.pop().expect("escxelem pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<EscapeXElemAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::EscXAttr, Vec::new());
    let popped = fx.stack.pop().expect("escxattr pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<EscapeXAttrAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // CheckFilter wraps; execute is the upstream false.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::CheckFilter, Vec::new());
    let popped = fx.stack.pop().expect("checkfilter pushes item");
    assert!(
        ffdec_lib::graph::item_arena::with_item(popped, |item| item
            .as_any()
            .downcast_ref::<FilteredCheckAvm2Item>()
            .is_some())
        .unwrap_or_default()
    );

    // DXNSLate queues a DefaultXmlNamespace.
    let mut fx = Fixture::new();
    fx.stack
        .push(ffdec_lib::graph::item_arena::alloc_current(int_item(1)));
    fx.translate(avm2_instructions::DXNSLate, Vec::new());
    assert!(
        fx.stack.output_queue.iter().any(|item| item
            .slot_rc()
            .as_any()
            .downcast_ref::<DefaultXmlNamespace>()
            .is_some()),
        "dxnslate queues default xml namespace"
    );
}

#[test]
fn xml_package_execute() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);

    // EscXElem execute: toString round-trip.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::EscXElem, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Number(42.0));
    assert!(
        behavior_for(avm2_instructions::EscXElem)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Str("42".to_string())]);

    // DXNSLate execute pops and returns true.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::DXNSLate, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Str("ns".to_string()));
    assert!(
        behavior_for(avm2_instructions::DXNSLate)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert!(lda.operand_stack.is_empty());

    // CheckFilter execute returns false upstream.
    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::CheckFilter, Vec::new());
    let mut lda = LocalDataArea::new();
    lda.operand_stack.push(EcmaValue::Undefined);
    assert!(
        !behavior_for(avm2_instructions::CheckFilter)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
}
