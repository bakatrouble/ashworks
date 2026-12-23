// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 model infrastructure
//! (`DirectValueActionItem`, `ConstantPool`, the action
//! dialect, `ActionLocalData`, `ActionGraphSource`).

use ffdec_lib::flash::action::action_local_data::NewWithAllInputs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::action_graph_source::ActionGraphSource;
use ffdec_lib::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use ffdec_lib::flash::action::action_local_data::ActionLocalData;
use ffdec_lib::flash::action::model::constant_pool::ConstantPool;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::swf4::push::{ConstantIndex, PushValue, RegisterNumber};
use ffdec_lib::flash::base_local_data::BaseLocalData;
use ffdec_lib::graph::graph_source::GraphSource;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::simple_value::SimpleValue;

/// Wrap a concrete item value as a `GraphItem`.
fn boxed(item: impl Into<GraphItem>) -> GraphItem {
    item.into()
}

fn render(item: &GraphItem) -> String {
    let local_data = LocalDataParts::new();
    let writer = item
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    writer.as_str().to_string()
}

#[test]
fn direct_value_results_and_printing() {
    let text = DirectValueActionItem::new_value(PushValue::Str("hi".to_string()));
    assert_eq!(
        boxed(text.arena_copy()).get_result(),
        Some(EcmaValue::Str("hi".to_string()))
    );
    assert_eq!(render(&boxed(text.arena_copy())), "\"hi\"");
    assert!(boxed(text.arena_copy()).is_compile_time());
    assert!(text.is_simple_value());
    assert_eq!(boxed(text.arena_copy()).get_as_long(), 0);

    let number_text = DirectValueActionItem::new_value(PushValue::Str("12".to_string()));
    assert_eq!(boxed(number_text.arena_copy()).get_as_long(), 12);

    let int_item = DirectValueActionItem::new_value(PushValue::Int(42));
    assert_eq!(
        boxed(int_item.arena_copy()).get_result(),
        Some(EcmaValue::Number(42.0))
    );
    assert_eq!(boxed(int_item.arena_copy()).get_as_long(), 42);
    assert_eq!(render(&boxed(int_item.arena_copy())), "42");

    let bool_item = DirectValueActionItem::new_value(PushValue::Bool(true));
    assert_eq!(
        boxed(bool_item.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    assert_eq!(boxed(bool_item.arena_copy()).get_as_long(), 1);
}

#[test]
fn direct_value_pool_and_register_items() {
    let pool_item = DirectValueActionItem::new_with_pool(
        PushValue::Constant(ConstantIndex::new(1)),
        Rc::from(vec!["zero".to_string(), "one".to_string()]),
    );
    assert!(pool_item.is_string());
    assert_eq!(pool_item.get_as_string(), Some("one".to_string()));
    assert_eq!(render(&boxed(pool_item.arena_copy())), "\"one\"");

    let root_register = DirectValueActionItem::new_value(PushValue::Register(RegisterNumber {
        number: 0,
        name: Some("_root".to_string()),
    }));
    assert!(root_register.is_simple_value());
    assert_eq!(
        boxed(root_register.arena_copy()).get_result(),
        Some(EcmaValue::Undefined)
    );

    let plain_register =
        DirectValueActionItem::new_value(PushValue::Register(RegisterNumber::new(3)));
    assert!(!plain_register.is_simple_value());
    assert_eq!(render(&boxed(plain_register.arena_copy())), "reg3");
    // Register appendTo records HighlightData src-data
    // (localName/regIndex, DirectValueActionItem.java:204-208;
    // landed 6e-110).
    let src_data = boxed(plain_register.arena_copy())
        .base()
        .src_data_snapshot()
        .expect("src-data");
    assert_eq!(src_data.local_name.as_deref(), Some("reg3"));
    assert_eq!(src_data.reg_index, 3);
}

#[test]
fn direct_value_equals_and_hash() {
    let first = DirectValueActionItem::new(None, None, 5, PushValue::Int(42), Rc::default());
    let same_pos = DirectValueActionItem::new(None, None, 5, PushValue::Int(42), Rc::default());
    let other_pos = DirectValueActionItem::new(None, None, 6, PushValue::Int(42), Rc::default());
    assert!(boxed(first.arena_copy()).item_equals(&Rc::new(boxed(same_pos.arena_copy()))));
    assert!(boxed(first.arena_copy()).value_equals(&Rc::new(boxed(other_pos.arena_copy()))));
    assert!(!boxed(first.arena_copy()).item_equals(&Rc::new(boxed(other_pos.arena_copy()))));
    assert_eq!(first.java_hash_code(), same_pos.java_hash_code());

    let pool = ConstantPool::new(vec!["a".to_string(), "b".to_string()]);
    assert!(!pool.is_empty());
    assert_eq!(pool.java_to_string(), "x [a, b]");
}

#[test]
fn action_dialect_val_to_item_and_temporary() {
    let dialect = ActionGraphTargetDialect::instance();
    assert_eq!(dialect.get_name(), "Action");
    assert!(!dialect.does_allow_multilevel_breaks());

    let true_item = dialect.val_to_item(&EcmaValue::Bool(true));
    assert_eq!(render(&must_rc(true_item)), "true");
    let text_item = dialect.val_to_item(&EcmaValue::Str("x".to_string()));
    assert_eq!(
        with_item(text_item, GraphItem::get_result).flatten(),
        Some(EcmaValue::Str("x".to_string()))
    );
    let null_item = dialect.val_to_item(&EcmaValue::Null);
    assert_eq!(
        with_item(null_item, GraphItem::get_result).flatten(),
        Some(EcmaValue::Null)
    );

    let local_data = LocalDataParts::new();
    let value = alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Int(1))));
    let text = dialect
        .temporary_declaration_tokens(&local_data.shared, &local_data.state, "", 3, value)
        .render_as2();
    assert!(text.starts_with("var _temp_3"), "got: {text}");
}

#[test]
fn action_local_data_shared_registries() {
    let reg_names = Rc::new(RefCell::new(HashMap::new()));
    let variables = Rc::new(RefCell::new(HashMap::new()));
    let functions = Rc::new(RefCell::new(HashMap::new()));
    let mut data = ActionLocalData::new_with_all(
        Vec::new(),
        &NewWithAllInputs {
            second_pass_data: None,
            inside_do_init_action: true,
            reg_names: reg_names.clone(),
            variables,
            functions,
            uninitialized_class_traits: HashMap::new(),
            used_deobfuscations: HashSet::new(),
            switch_cases: Vec::new(),
        },
    );
    assert!(data.inside_do_init_action);
    assert_eq!(data.swf_version(), -1);
    reg_names.borrow_mut().insert(1, "r1".to_string());
    let dyn_data: &mut dyn BaseLocalData = &mut data;
    let downcast = dyn_data
        .as_any()
        .downcast_ref::<ActionLocalData>()
        .expect("local data downcasts");
    assert_eq!(downcast.reg_names.borrow().get(&1), Some(&"r1".to_string()));

    let fresh = ActionLocalData::new(
        None,
        false,
        HashMap::new(),
        HashSet::new(),
        Vec::new(),
        Vec::new(),
    );
    assert!(!fresh.inside_do_init_action);
    assert!(fresh.reg_names.borrow().is_empty());
}

#[test]
fn action_graph_source_navigation() {
    // Push "a"; Pop; End.
    let bytes: [u8; 8] = [0x96, 0x03, 0x00, 0x00, b'a', 0x00, 0x17, 0x00];
    let list = read_action_list_from_bytes(&bytes, 4);
    let source = ActionGraphSource::from_action_list(
        "test",
        false,
        list,
        Rc::new(RefCell::new(HashMap::new())),
        Rc::new(RefCell::new(HashMap::new())),
        Rc::new(RefCell::new(HashMap::new())),
        0,
    );
    assert_eq!(source.size(), 3);
    assert!(!source.is_empty());
    assert_eq!(source.pos2adr(0), 0);
    assert_eq!(source.pos2adr(1), 6);
    assert_eq!(source.pos2adr(2), 7);
    assert_eq!(source.adr2pos(6), 1);
    assert_eq!(source.adr2pos(999), 3);
    assert_eq!(source.adr2pos(5), -1);
    assert_eq!(source.adr2pos_nearest(5, true), 1);
    assert_eq!(source.adr2pos_nearest(5, false), 1);
    assert_eq!(source.get(1).get_address(), 6);
    assert!(source.get_important_addresses().is_empty());
    assert_eq!(source.ins_to_string(0), "Action150");
    assert_eq!(source.get_path(), "test");
}

use ffdec_lib::flash::action::model::operations::{
    AddActionItem, AndActionItem, BitAndActionItem, BitXorActionItem, DivideActionItem,
    LShiftActionItem, ModuloActionItem, MultiplyActionItem, OrActionItem, SubtractActionItem,
    URShiftActionItem,
};
use ffdec_lib::graph::model::compoundable_binary_op::is_compoundable_binary_op;

fn int_value(number: i64) -> GraphItem {
    boxed(DirectValueActionItem::new_value(PushValue::Int(number)))
}

#[test]
fn as2_arithmetic_ops_results_and_printing() {
    let multiply = MultiplyActionItem::new(
        None,
        None,
        alloc_current(int_value(6)),
        alloc_current(int_value(7)),
    );
    assert_eq!(
        boxed(multiply.arena_copy()).get_result(),
        Some(EcmaValue::Number(42.0))
    );
    assert_eq!(render(&boxed(multiply.arena_copy())), "6 * 7");
    assert!(is_compoundable_binary_op(alloc_current(boxed(
        multiply.arena_copy()
    ))));

    let divide = DivideActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(0)),
    );
    assert_eq!(
        boxed(divide.arena_copy()).get_result(),
        Some(EcmaValue::Number(f64::INFINITY))
    );
    let divide_neg = DivideActionItem::new(
        None,
        None,
        alloc_current(int_value(-1)),
        alloc_current(int_value(0)),
    );
    assert_eq!(
        boxed(divide_neg.arena_copy()).get_result(),
        Some(EcmaValue::Number(f64::NEG_INFINITY))
    );

    let modulo = ModuloActionItem::new(
        None,
        None,
        alloc_current(int_value(7)),
        alloc_current(int_value(3)),
    );
    assert_eq!(
        boxed(modulo.arena_copy()).get_result(),
        Some(EcmaValue::Number(1.0))
    );

    let subtract = SubtractActionItem::new(
        None,
        None,
        alloc_current(int_value(0)),
        alloc_current(int_value(5)),
    );
    assert_eq!(
        boxed(subtract.arena_copy()).get_result(),
        Some(EcmaValue::Number(-5.0))
    );
    assert_eq!(render(&boxed(subtract.arena_copy())), "-5");

    let add_v2 = AddActionItem::new(
        None,
        None,
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        )))),
        alloc_current(int_value(1)),
        true,
    );
    assert_eq!(
        boxed(add_v2.arena_copy()).get_result(),
        Some(EcmaValue::Str("a1".to_string()))
    );
    assert_eq!(add_v2.get_precedence(), 4);
}

#[test]
fn as2_bitwise_and_logical_ops() {
    let bit_and = BitAndActionItem::new(
        None,
        None,
        alloc_current(int_value(255)),
        alloc_current(int_value(16)),
    );
    assert_eq!(
        boxed(bit_and.arena_copy()).get_result(),
        Some(EcmaValue::Number(16.0))
    );
    assert_eq!(render(&boxed(bit_and.arena_copy())), "0xFF & 0x10");

    let bit_xor = BitXorActionItem::new(
        None,
        None,
        alloc_current(int_value(5)),
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Double(
            4_294_967_295.0,
        )))),
    );
    assert_eq!(render(&boxed(bit_xor.arena_copy())), "~5");

    let lshift = LShiftActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(33)),
    );
    assert_eq!(
        boxed(lshift.arena_copy()).get_result(),
        Some(EcmaValue::Number(2.0))
    );

    let urshift = URShiftActionItem::new(
        None,
        None,
        alloc_current(int_value(-1)),
        alloc_current(int_value(0)),
    );
    assert_eq!(
        boxed(urshift.arena_copy()).get_result(),
        Some(EcmaValue::Number(4_294_967_295.0))
    );

    let and_item = AndActionItem::new(
        None,
        None,
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Bool(
            true,
        )))),
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Bool(
            false,
        )))),
    );
    assert_eq!(
        boxed(and_item.arena_copy()).get_result(),
        Some(EcmaValue::Bool(false))
    );

    let or_item = OrActionItem::new(
        None,
        None,
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Bool(
            false,
        )))),
        alloc_current(boxed(DirectValueActionItem::new_value(PushValue::Bool(
            true,
        )))),
    );
    assert_eq!(
        boxed(or_item.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    let or_type =
        boxed(or_item.arena_copy()).return_type(alloc_current(boxed(or_item.arena_copy())));
    assert_eq!(render(&must_rc(or_type)), "Boolean");
}

use ffdec_lib::flash::action::model::operations::{
    EqActionItem, GeActionItem, GtActionItem, InActionItem, InstanceOfActionItem, LeActionItem,
    LtActionItem, NeqActionItem, StrictEqActionItem, StringEqActionItem, StringLtActionItem,
    StringNeActionItem,
};
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::logical_op_item::LogicalOpItem;
use ffdec_lib::graph::unit_arena::must_rc;

mod comparison_ops;
