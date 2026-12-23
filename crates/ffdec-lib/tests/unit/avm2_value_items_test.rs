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
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::flash::abc::types::decimal128::Decimal128;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::unit_arena::must_rc;

fn int_item(value: i32) -> GraphItem {
    GraphItem::from(IntegerValueAvm2Item::new(None, None, value))
}

fn string_item(value: &str) -> GraphItem {
    GraphItem::from(StringAvm2Item::new(None, None, value.to_string()))
}

#[test]
fn float_decimal_value_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let float_item = FloatValueAvm2Item::new(None, None, 1.5);
    assert_eq!(
        render(&GraphItem::from(float_item.arena_copy()), &local_data),
        "1.5f"
    );
    assert_eq!(
        GraphItem::from(float_item.arena_copy()).get_result(),
        Some(EcmaValue::Number(1.5))
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(float_item.arena_copy())
                    .return_type(alloc_current(Box::new(float_item.arena_copy())))
            ),
            &local_data
        ),
        "float"
    );
    assert!(GraphItem::from(float_item.arena_copy()).is_compile_time());
    assert!(float_item.is_simple_value());

    let float_int = FloatValueAvm2Item::new(None, None, 2.0);
    assert_eq!(
        render(&GraphItem::from(float_int.arena_copy()), &local_data),
        "2f"
    );

    let float_nan = FloatValueAvm2Item::new(None, None, f32::NAN);
    assert_eq!(
        render(&GraphItem::from(float_nan.arena_copy()), &local_data),
        "NaN"
    );

    let float4 = Float4ValueAvm2Item::new(None, None, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(
        render(&GraphItem::from(float4.arena_copy()), &local_data),
        "float4(1f, 2f, 3f, 4f)"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(float4.arena_copy())
                    .return_type(alloc_current(Box::new(float4.arena_copy())))
            ),
            &local_data
        ),
        "Number"
    );

    let decimal = DecimalValueAvm2Item::new(
        None,
        None,
        Decimal128::from_ieee_bytes(&[0x22, 0x07, 0xc0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x15]),
    );
    assert_eq!(
        render(&GraphItem::from(decimal.arena_copy()), &local_data),
        "1.5m"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(decimal.arena_copy())
                    .return_type(alloc_current(Box::new(decimal.arena_copy())))
            ),
            &local_data
        ),
        "Number"
    );
    assert!(GraphItem::from(decimal.arena_copy()).is_compile_time());
}

#[test]
fn alchemy_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let load =
        AlchemyLoadAvm2Item::new(None, None, alloc_current(int_item(5)), "i".to_string(), 32);
    assert_eq!(
        render(&GraphItem::from(load.arena_copy()), &local_data),
        "li32(5)"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(load.arena_copy())
                    .return_type(alloc_current(Box::new(load.arena_copy())))
            ),
            &local_data
        ),
        "int"
    );

    let load_f4 =
        AlchemyLoadAvm2Item::new(None, None, alloc_current(int_item(5)), "f4".to_string(), 4);
    assert_eq!(
        render(&GraphItem::from(load_f4.arena_copy()), &local_data),
        "lf32x4(5)"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(load_f4.arena_copy())
                    .return_type(alloc_current(Box::new(load_f4.arena_copy())))
            ),
            &local_data
        ),
        "float4"
    );

    let sign_extend = AlchemySignExtendAvm2Item::new(None, None, alloc_current(int_item(3)), 8);
    assert_eq!(
        render(&GraphItem::from(sign_extend.arena_copy()), &local_data),
        "si8(3)"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(sign_extend.arena_copy())
                    .return_type(alloc_current(Box::new(sign_extend.arena_copy())))
            ),
            &local_data
        ),
        "int"
    );

    let store = AlchemyStoreAvm2Item::new(
        None,
        None,
        alloc_current(int_item(1)),
        alloc_current(int_item(2)),
        "i".to_string(),
        16,
    );
    assert_eq!(
        render(&GraphItem::from(store.arena_copy()), &local_data),
        "si16(1, 2)"
    );
    assert!(!GraphItem::from(store.arena_copy()).has_return_value());
}

#[test]
fn init_vector_item() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let init_vector = InitVectorAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(TypeItem::int())),
        vec![alloc_current(int_item(1)), alloc_current(int_item(2))],
    );
    assert_eq!(
        render(&GraphItem::from(init_vector.arena_copy()), &local_data),
        "new <int>[1, 2]"
    );
    let return_type_text = render(
        &must_rc(
            GraphItem::from(init_vector.arena_copy())
                .return_type(alloc_current(Box::new(init_vector.arena_copy()))),
        ),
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
        alloc_current(int_item(1)),
        vec![alloc_current(int_item(2))],
    );
    let text = render(&GraphItem::from(with_item.arena_copy()), &local_data);
    assert!(text.starts_with("with(1)"), "got: {text}");
    assert!(!GraphItem::from(with_item.arena_copy()).needs_semicolon());
    assert!(GraphItem::from(with_item.arena_copy()).handles_new_line());
    assert!(!GraphItem::from(with_item.arena_copy()).has_return_value());

    let with_end = WithEndAvm2Item::new(None, None, alloc_current(int_item(1)));
    let end_text = render(&GraphItem::from(with_end.arena_copy()), &local_data);
    assert!(end_text.contains('}'), "got: {end_text}");
    assert!(!GraphItem::from(with_end.arena_copy()).needs_semicolon());

    let with_object = WithObjectAvm2Item::new(None, None, alloc_current(int_item(1)));
    assert_eq!(
        render(&GraphItem::from(with_object.arena_copy()), &local_data),
        ""
    );
    assert!(!GraphItem::from(with_object.arena_copy()).has_return_value());
}

#[test]
fn xml_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let single = XmlAvm2Item::new(None, None, vec![alloc_current(string_item("<a>text</a>"))]);
    assert_eq!(
        render(&GraphItem::from(single.arena_copy()), &local_data),
        "<a>text</a>"
    );
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(single.arena_copy())
                    .return_type(alloc_current(Box::new(single.arena_copy())))
            ),
            &local_data
        ),
        "XML"
    );

    let multi = XmlAvm2Item::new(
        None,
        None,
        vec![
            alloc_current(string_item("<a b=\"")),
            alloc_current(Box::new(EscapeXAttrAvm2Item::new(
                None,
                None,
                alloc_current(int_item(1)),
            ))),
            alloc_current(string_item("\">x</a>")),
        ],
    );
    // Java strips the quotes adjacent to the escape item.
    assert_eq!(
        render(&GraphItem::from(multi.arena_copy()), &local_data),
        "<a b={1}>x</a>"
    );

    let attr_newline = XmlAvm2Item::new(
        None,
        None,
        vec![alloc_current(string_item("<a b=\"x\ny\"/>"))],
    );
    assert_eq!(
        render(&GraphItem::from(attr_newline.arena_copy()), &local_data),
        "<a b=\"x&#10;y\"/>"
    );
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
    assert_eq!(
        render(&GraphItem::from(literal.arena_copy()), &local_data),
        "/a\\/b/i"
    );
    assert!(GraphItem::from(literal.arena_copy()).is_compile_time());
    assert_eq!(
        render(
            &must_rc(
                GraphItem::from(literal.arena_copy())
                    .return_type(alloc_current(Box::new(literal.arena_copy())))
            ),
            &local_data
        ),
        "RegExp"
    );

    let constructed = RegExpAvm2Item::new("a/b".to_string(), String::new(), None, None);
    assert_eq!(
        render(&GraphItem::from(constructed.arena_copy()), &local_data),
        "new RegExp(\"a/b\")"
    );

    let with_modifier = RegExpAvm2Item::new("a/b".to_string(), "gi".to_string(), None, None);
    assert_eq!(
        render(&GraphItem::from(with_modifier.arena_copy()), &local_data),
        "new RegExp(\"a/b\",\"gi\")"
    );
}
