// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-4 tests: `AVM2Code.toGraphTargetItems`
//! straight line + slot-collection helpers.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::to_graph_items_helpers::{
    collect_uninitialized_instance_slots, is_method_local_item,
};
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::scope_stack::ScopeStack;

use crate::avm2_property_fixture::make_abc;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

fn straight_code() -> Avm2Code {
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    code
}

fn body() -> Rc<abc::structured::MethodBody> {
    Rc::new(abc::structured::MethodBody {
        method: 0,
        max_stack: 1,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    })
}

#[test]
fn to_graph_target_items_straight_line() {
    let mut code = straight_code();
    let mut convert_data = ConvertData::new();
    let items = code.to_graph_target_items(
        HashSet::new(),
        10,
        Vec::new(),
        None,
        false,
        &mut convert_data,
        "test",
        0,
        false,
        0,
        -1,
        Rc::new(make_abc()),
        Some(body()),
        HashMap::new(),
        Rc::new(RefCell::new(ScopeStack::new(true))),
        0,
        Vec::new(),
        None,
        0,
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
        Vec::new(),
    );
    assert!(!items.is_empty(), "graph items produced");
    assert!(
        items.iter().any(|item| item
            .as_any()
            .downcast_ref::<
                ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item,
            >()
            .is_some()
            || item
                .as_any()
                .downcast_ref::<
                    ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item,
                >()
                .is_some()),
        "declaration or setlocal produced"
    );
}

#[test]
fn to_graph_target_items_with_init_traits_no_match() {
    let mut code = straight_code();
    let mut convert_data = ConvertData::new();
    // Slot trait (tag 0) named by multiname 1 with no
    // ABC constant value: promotion loop breaks on the
    // first non-property item (instance initializer).
    let traits = vec![abc::structured::Trait {
        name: 1,
        kind: 0,
        slot_or_disp: 1,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    }];
    let items = code.to_graph_target_items(
        HashSet::new(),
        10,
        Vec::new(),
        None,
        false,
        &mut convert_data,
        "test",
        0,
        false,
        0,
        0,
        Rc::new(make_abc()),
        Some(body()),
        HashMap::new(),
        Rc::new(RefCell::new(ScopeStack::new(true))),
        -1,
        Vec::new(),
        Some(traits),
        0,
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
        Vec::new(),
    );
    assert!(!items.is_empty(), "items produced with init traits");
    assert!(
        convert_data.assigned_values.is_empty(),
        "no promotion without a matching property init"
    );
}

#[test]
fn collect_uninitialized_slots_filters() {
    let abc = make_abc();
    let convert_data = ConvertData::new();
    let slot = |name: u32, kind: u8, value_kind: u8| abc::structured::Trait {
        name,
        kind,
        slot_or_disp: 1,
        type_or_target: 0,
        value: 0,
        value_kind,
        metadata: None,
    };
    let traits = vec![
        slot(1, 0, 0), // slot without constant -> collected
        slot(1, 6, 3), // const with constant value -> skipped
        slot(1, 1, 0), // method trait -> skipped
        slot(0, 0, 0), // nameless -> skipped
    ];
    let (mut slots, mut names) = (Vec::new(), HashSet::new());
    collect_uninitialized_instance_slots(&abc, &traits, &convert_data, &mut slots, &mut names);
    assert_eq!(slots, vec![1]);
    assert!(names.contains(&1), "multiname name index collected");
}

#[test]
fn is_method_local_item_shapes() {
    let local = LocalRegAvm2Item::new(None, None, 1, None, None);
    assert!(is_method_local_item(&local));
    let plain = IntegerValueItem::new(None, None, None, 3);
    assert!(!is_method_local_item(&plain));
}
