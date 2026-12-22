// SPDX-License-Identifier: LGPL-3.0-or-later
//! Float/decimal values, Alchemy
//! items, InitVector, TraitSlotConst, With family, XML,
//! RegExp.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::alchemy_load_avm2_item::AlchemyLoadAvm2Item;
use ffdec_lib::flash::abc::avm2::model::alchemy_sign_extend_avm2_item::AlchemySignExtendAvm2Item;
use ffdec_lib::flash::abc::avm2::model::alchemy_store_avm2_item::AlchemyStoreAvm2Item;
use ffdec_lib::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use ffdec_lib::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::reg_exp_avm2_item::{
    RegExpAvm2Item, escape_reg_exp_string,
};
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use ffdec_lib::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use ffdec_lib::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
use ffdec_lib::flash::abc::avm2::model::xml_avm2_item::XmlAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn string_item(value: &str) -> Box<dyn GraphTargetItem> {
    Box::new(StringAvm2Item::new(None, None, value.to_string()))
}

#[test]
fn float_decimal_value_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let float_item = FloatValueAvm2Item::new(None, None, 1.5);
    assert_eq!(render(&float_item, &local_data), "1.5f");
    assert_eq!(float_item.get_result(), Some(EcmaValue::Number(1.5)));
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(float_item.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(float_item.arena_copy()))
            )),
            &local_data
        ),
        "float"
    );
    assert!(float_item.is_compile_time());
    assert!(float_item.is_simple_value());

    let float_int = FloatValueAvm2Item::new(None, None, 2.0);
    assert_eq!(render(&float_int, &local_data), "2f");

    let float_nan = FloatValueAvm2Item::new(None, None, f32::NAN);
    assert_eq!(render(&float_nan, &local_data), "NaN");

    let float4 = Float4ValueAvm2Item::new(None, None, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(render(&float4, &local_data), "float4(1f,2f,3f,4f)");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(float4.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(float4.arena_copy()))
            )),
            &local_data
        ),
        "Number"
    );

    let decimal = DecimalValueAvm2Item::new(
        None,
        None,
        ffdec_lib::flash::abc::types::decimal128::Decimal128::from_ieee_bytes(&[
            0x22, 0x07, 0xc0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x15,
        ]),
    );
    assert_eq!(render(&decimal, &local_data), "1.5m");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(decimal.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(decimal.arena_copy()))
            )),
            &local_data
        ),
        "Number"
    );
    assert!(decimal.is_compile_time());
}

#[test]
fn alchemy_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let load = AlchemyLoadAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        "i".to_string(),
        32,
    );
    assert_eq!(render(&load, &local_data), "li32(5)");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(load.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(load.arena_copy()))
            )),
            &local_data
        ),
        "int"
    );

    let load_f4 = AlchemyLoadAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        "f4".to_string(),
        4,
    );
    assert_eq!(render(&load_f4, &local_data), "lf32x4(5)");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(load_f4.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(load_f4.arena_copy()))
            )),
            &local_data
        ),
        "float4"
    );

    let sign_extend = AlchemySignExtendAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
        8,
    );
    assert_eq!(render(&sign_extend, &local_data), "si8(3)");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(sign_extend.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(sign_extend.arena_copy()))
            )),
            &local_data
        ),
        "int"
    );

    let store = AlchemyStoreAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        "i".to_string(),
        16,
    );
    assert_eq!(render(&store, &local_data), "si16(1,2)");
    assert!(!store.has_return_value());
}

#[test]
fn init_vector_item() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let init_vector = InitVectorAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::int())),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ],
    );
    assert_eq!(render(&init_vector, &local_data), "<int>[1,2]");
    let return_type_text = render(
        &**ffdec_lib::graph::unit_arena::must_rc(init_vector.return_type(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(init_vector.arena_copy())),
        )),
        &local_data,
    );
    assert!(
        return_type_text.contains("Vector"),
        "got: {return_type_text}"
    );
}

#[test]
fn with_family_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let with_item = WithAvm2Item::new_with_items(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        vec![ffdec_lib::graph::item_arena::alloc_current(int_item(2))],
    );
    let text = render(&with_item, &local_data);
    assert!(text.starts_with("with(1)"), "got: {text}");
    assert!(!with_item.needs_semicolon());
    assert!(with_item.handles_new_line());
    assert!(!with_item.has_return_value());

    let with_end = WithEndAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
    );
    let end_text = render(&with_end, &local_data);
    assert!(end_text.contains('}'), "got: {end_text}");
    assert!(!with_end.needs_semicolon());

    let with_object = WithObjectAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
    );
    assert_eq!(render(&with_object, &local_data), "");
    assert!(!with_object.has_return_value());
}

#[test]
fn xml_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let single = XmlAvm2Item::new(
        None,
        None,
        vec![ffdec_lib::graph::item_arena::alloc_current(string_item(
            "<a>text</a>",
        ))],
    );
    assert_eq!(render(&single, &local_data), "<a>text</a>");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(single.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(single.arena_copy()))
            )),
            &local_data
        ),
        "XML"
    );

    let multi = XmlAvm2Item::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(string_item("<a b=\"")),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(EscapeXAttrAvm2Item::new(
                None,
                None,
                ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ))),
            ffdec_lib::graph::item_arena::alloc_current(string_item("\">x</a>")),
        ],
    );
    // Java strips the quotes adjacent to the escape item.
    assert_eq!(render(&multi, &local_data), "<a b={1}>x</a>");

    let attr_newline = XmlAvm2Item::new(
        None,
        None,
        vec![ffdec_lib::graph::item_arena::alloc_current(string_item(
            "<a b=\"x\ny\"/>",
        ))],
    );
    assert_eq!(render(&attr_newline, &local_data), "<a b=\"x&#10;y\"/>");
}

#[test]
fn regexp_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    assert_eq!(escape_reg_exp_string("a/b"), None);
    assert_eq!(escape_reg_exp_string("a\\"), None);
    assert_eq!(escape_reg_exp_string("a\\/b"), Some("a\\/b".to_string()));
    assert_eq!(escape_reg_exp_string("a\tb"), Some("a\\tb".to_string()));
    assert_eq!(escape_reg_exp_string("\u{1}"), Some("\\x01".to_string()));

    let literal = RegExpAvm2Item::new("a\\/b".to_string(), "i".to_string(), None, None);
    assert_eq!(render(&literal, &local_data), "/a\\/b/i");
    assert!(literal.is_compile_time());
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(literal.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(literal.arena_copy()))
            )),
            &local_data
        ),
        "RegExp"
    );

    let constructed = RegExpAvm2Item::new("a/b".to_string(), String::new(), None, None);
    assert_eq!(render(&constructed, &local_data), "new RegExp(\"a/b\")");

    let with_modifier = RegExpAvm2Item::new("a/b".to_string(), "gi".to_string(), None, None);
    assert_eq!(
        render(&with_modifier, &local_data),
        "new RegExp(\"a/b\",\"gi\")"
    );
}
