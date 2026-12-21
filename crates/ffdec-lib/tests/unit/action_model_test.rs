// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 model infrastructure
//! (`DirectValueActionItem`, `ConstantPool`, the action
//! dialect, `ActionLocalData`, `ActionGraphSource`).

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
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::simple_value::SimpleValue;

fn render(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let writer = item.tokens(&local_data).render_as3();
    writer.as_str().to_string()
}

#[test]
fn direct_value_results_and_printing() {
    let text = DirectValueActionItem::new_value(PushValue::Str("hi".to_string()));
    assert_eq!(text.get_result(), Some(EcmaValue::Str("hi".to_string())));
    assert_eq!(render(&text), "\"hi\"");
    assert!(text.is_compile_time());
    assert!(text.is_simple_value());
    assert_eq!(text.get_as_long(), 0);

    let number_text = DirectValueActionItem::new_value(PushValue::Str("12".to_string()));
    assert_eq!(number_text.get_as_long(), 12);

    let int_item = DirectValueActionItem::new_value(PushValue::Int(42));
    assert_eq!(int_item.get_result(), Some(EcmaValue::Number(42.0)));
    assert_eq!(int_item.get_as_long(), 42);
    assert_eq!(render(&int_item), "42");

    let bool_item = DirectValueActionItem::new_value(PushValue::Bool(true));
    assert_eq!(bool_item.get_result(), Some(EcmaValue::Bool(true)));
    assert_eq!(bool_item.get_as_long(), 1);
}

#[test]
fn direct_value_pool_and_register_items() {
    let pool_item = DirectValueActionItem::new_with_pool(
        PushValue::Constant(ConstantIndex::new(1)),
        std::rc::Rc::from(vec!["zero".to_string(), "one".to_string()]),
    );
    assert!(pool_item.is_string());
    assert_eq!(pool_item.get_as_string(), Some("one".to_string()));
    assert_eq!(render(&pool_item), "\"one\"");

    let root_register = DirectValueActionItem::new_value(PushValue::Register(RegisterNumber {
        number: 0,
        name: Some("_root".to_string()),
    }));
    assert!(root_register.is_simple_value());
    assert_eq!(root_register.get_result(), Some(EcmaValue::Undefined));

    let plain_register =
        DirectValueActionItem::new_value(PushValue::Register(RegisterNumber::new(3)));
    assert!(!plain_register.is_simple_value());
    assert_eq!(render(&plain_register), "reg3");
    // Register appendTo records HighlightData src-data
    // (localName/regIndex, DirectValueActionItem.java:204-208;
    // landed 6e-110).
    let src_data = plain_register.base().src_data_snapshot().expect("src-data");
    assert_eq!(src_data.local_name.as_deref(), Some("reg3"));
    assert_eq!(src_data.reg_index, 3);
}

#[test]
fn direct_value_equals_and_hash() {
    let first =
        DirectValueActionItem::new(None, None, 5, PushValue::Int(42), std::rc::Rc::default());
    let same_pos =
        DirectValueActionItem::new(None, None, 5, PushValue::Int(42), std::rc::Rc::default());
    let other_pos =
        DirectValueActionItem::new(None, None, 6, PushValue::Int(42), std::rc::Rc::default());
    assert!(first.item_equals(&same_pos));
    assert!(first.value_equals(&other_pos));
    assert!(!first.item_equals(&other_pos));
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
    assert_eq!(render(true_item.as_ref()), "true");
    let text_item = dialect.val_to_item(&EcmaValue::Str("x".to_string()));
    assert_eq!(
        text_item.get_result(),
        Some(EcmaValue::Str("x".to_string()))
    );
    let null_item = dialect.val_to_item(&EcmaValue::Null);
    assert_eq!(null_item.get_result(), Some(EcmaValue::Null));

    let local_data = LocalData::new();
    let value = DirectValueActionItem::new_value(PushValue::Int(1));
    let text = dialect
        .temporary_declaration_tokens(&local_data, "", 3, &value)
        .render_as2();
    assert!(text.starts_with("var _temp_3"), "got: {text}");
}

#[test]
fn action_local_data_shared_registries() {
    let reg_names = Rc::new(RefCell::new(HashMap::new()));
    let variables = Rc::new(RefCell::new(HashMap::new()));
    let functions = Rc::new(RefCell::new(HashMap::new()));
    let mut data = ActionLocalData::new_with_all(
        None,
        true,
        reg_names.clone(),
        variables,
        functions,
        HashMap::new(),
        HashSet::new(),
        Vec::new(),
        Vec::new(),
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

fn int_value(number: i64) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Int(number)))
}

#[test]
fn as2_arithmetic_ops_results_and_printing() {
    let multiply = MultiplyActionItem::new(None, None, int_value(6), int_value(7));
    assert_eq!(multiply.get_result(), Some(EcmaValue::Number(42.0)));
    assert_eq!(render(&multiply), "6 * 7");
    assert!(is_compoundable_binary_op(&multiply));

    let divide = DivideActionItem::new(None, None, int_value(1), int_value(0));
    assert_eq!(divide.get_result(), Some(EcmaValue::Number(f64::INFINITY)));
    let divide_neg = DivideActionItem::new(None, None, int_value(-1), int_value(0));
    assert_eq!(
        divide_neg.get_result(),
        Some(EcmaValue::Number(f64::NEG_INFINITY))
    );

    let modulo = ModuloActionItem::new(None, None, int_value(7), int_value(3));
    assert_eq!(modulo.get_result(), Some(EcmaValue::Number(1.0)));

    let subtract = SubtractActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(0)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(5)),
    );
    assert_eq!(subtract.get_result(), Some(EcmaValue::Number(-5.0)));
    assert_eq!(render(&subtract), "- 5");

    let add_v2 = AddActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("a".to_string()),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        true,
    );
    assert_eq!(add_v2.get_result(), Some(EcmaValue::Str("a1".to_string())));
    assert_eq!(GraphTargetItem::get_precedence(&add_v2), 4);
}

#[test]
fn as2_bitwise_and_logical_ops() {
    let bit_and = BitAndActionItem::new(None, None, int_value(255), int_value(16));
    assert_eq!(bit_and.get_result(), Some(EcmaValue::Number(16.0)));
    assert_eq!(render(&bit_and), "0xFF & 0x10");

    let bit_xor = BitXorActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(5)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Double(4_294_967_295.0),
        ))),
    );
    assert_eq!(render(&bit_xor), "~5");

    let lshift = LShiftActionItem::new(None, None, int_value(1), int_value(33));
    assert_eq!(lshift.get_result(), Some(EcmaValue::Number(2.0)));

    let urshift = URShiftActionItem::new(None, None, int_value(-1), int_value(0));
    assert_eq!(
        urshift.get_result(),
        Some(EcmaValue::Number(4_294_967_295.0))
    );

    let and_item = AndActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Bool(true))),
        Box::new(DirectValueActionItem::new_value(PushValue::Bool(false))),
    );
    assert_eq!(and_item.get_result(), Some(EcmaValue::Bool(false)));

    let or_item = OrActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Bool(false))),
        Box::new(DirectValueActionItem::new_value(PushValue::Bool(true))),
    );
    assert_eq!(or_item.get_result(), Some(EcmaValue::Bool(true)));
    let or_type = or_item.return_type();
    assert_eq!(render(or_type.as_ref()), "Boolean");
}

use ffdec_lib::flash::action::model::operations::{
    EqActionItem, GeActionItem, GtActionItem, InActionItem, InstanceOfActionItem, LeActionItem,
    LtActionItem, NeqActionItem, StrictEqActionItem, StringEqActionItem, StringLtActionItem,
    StringNeActionItem,
};
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::logical_op_item::LogicalOpItem;

#[test]
fn as2_equality_ops_results() {
    let eq_v2 = EqActionItem::new(None, None, int_value(1), int_value(1), true);
    assert_eq!(eq_v2.get_result(), Some(EcmaValue::Bool(true)));
    let inverted = eq_v2.invert_item();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "1 != 1"
    );

    let eq_str = EqActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "1".to_string(),
        ))),
        int_value(1),
        true,
    );
    assert_eq!(eq_str.get_result(), Some(EcmaValue::Bool(true)));

    let neq = NeqActionItem::new(None, None, int_value(1), int_value(2), true);
    assert_eq!(neq.get_result(), Some(EcmaValue::Bool(true)));

    let strict = StrictEqActionItem::new(
        None,
        None,
        int_value(1),
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "1".to_string(),
        ))),
    );
    assert_eq!(strict.get_result(), Some(EcmaValue::Bool(false)));
    let inverted = strict.invert_item();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "1 !== \"1\""
    );
}

#[test]
fn as2_relational_ops_results_and_invert() {
    let lt = LtActionItem::new(None, None, int_value(1), int_value(2), true);
    assert_eq!(lt.get_result(), Some(EcmaValue::Bool(true)));
    let inverted = LogicalOpItem::invert(&lt, None);
    assert_eq!(render(inverted.as_ref()), "1 >= 2");

    let lt_undefined = LtActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "x".to_string(),
        ))),
        int_value(1),
        true,
    );
    assert_eq!(lt_undefined.get_result(), Some(EcmaValue::Undefined));

    let gt = GtActionItem::new(None, None, int_value(2), int_value(1));
    assert_eq!(gt.get_result(), Some(EcmaValue::Bool(true)));
    let le = LeActionItem::new(None, None, int_value(1), int_value(1));
    assert_eq!(le.get_result(), Some(EcmaValue::Bool(true)));
    let ge = GeActionItem::new(None, None, int_value(2), int_value(1), false);
    assert_eq!(ge.get_result(), Some(EcmaValue::Bool(true)));
}

#[test]
fn as2_string_comparison_ops() {
    let string_eq = StringEqActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
    );
    assert_eq!(string_eq.get_result(), Some(EcmaValue::Bool(true)));
    assert!(!string_eq.is_compile_time());
    let inverted = string_eq.invert_item();
    assert_eq!(render(inverted.as_ref()), "\"a\" ne \"a\"");

    let string_lt = StringLtActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "b".to_string(),
        ))),
    );
    assert_eq!(string_lt.get_result(), Some(EcmaValue::Bool(true)));

    let string_ne = StringNeActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(string_ne.get_result(), None);

    let in_item = InActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(in_item.get_result(), None);
    assert_eq!(in_item.get_operator(), "in");
    assert!(in_item.get_operator_instruction().is_empty());

    let instance_of = InstanceOfActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(instance_of.get_operator(), "instanceof");
    assert_eq!(instance_of.get_operator_instruction().len(), 1);
}
