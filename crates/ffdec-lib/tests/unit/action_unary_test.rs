// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 unary/pre-post model items
//! (split of `action_model_test` for the <400-line gate).

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::operations::{
    AddActionItem, PreDecrementActionItem, PreIncrementActionItem,
};
use ffdec_lib::flash::action::model::{
    AsciiToCharActionItem, CharToAsciiActionItem, DecrementActionItem, EnumeratedValueActionItem,
    IncrementActionItem, MBStringLengthActionItem, PostDecrementActionItem,
    PostIncrementActionItem, RandomNumberActionItem, SetTypeActionItem, StringExtractActionItem,
    StringLengthActionItem, ToIntegerActionItem, ToNumberActionItem, ToStringActionItem,
    TypeOfActionItem, is_set_type_action_item,
};
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::clone_id;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::unit_arena::must_rc;

fn render(item: &GraphItem) -> String {
    let local_data = LocalDataParts::new();
    let writer = item
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Int(
        number,
    ))))
}

fn str_value(text: &str) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
        text.to_string(),
    ))))
}

#[test]
fn as2_unary_conversion_items() {
    let to_number = ToNumberActionItem::new(None, None, alloc_current(clone_id(str_value("12"))));
    assert_eq!(
        GraphItem::from(to_number.arena_copy()).get_result(),
        Some(EcmaValue::Number(12.0))
    );
    assert_eq!(
        render(&GraphItem::from(to_number.arena_copy())),
        "Number(\"12\")"
    );

    let to_string = ToStringActionItem::new(None, None, alloc_current(clone_id(int_value(42))));
    assert_eq!(
        GraphItem::from(to_string.arena_copy()).get_result(),
        Some(EcmaValue::Str("42".to_string()))
    );
    assert_eq!(
        render(&GraphItem::from(to_string.arena_copy())),
        "String(42)"
    );

    let to_int = ToIntegerActionItem::new(
        None,
        None,
        alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Double(3.7),
        ))),
    );
    assert_eq!(
        GraphItem::from(to_int.arena_copy()).get_result(),
        Some(EcmaValue::Number(3.0))
    );

    let chr = AsciiToCharActionItem::new(None, None, alloc_current(clone_id(int_value(65))));
    assert_eq!(
        GraphItem::from(chr.arena_copy()).get_result(),
        Some(EcmaValue::Str("A".to_string()))
    );
    assert_eq!(render(&GraphItem::from(chr.arena_copy())), "chr(65)");

    let ord = CharToAsciiActionItem::new(None, None, alloc_current(clone_id(str_value("A"))));
    assert_eq!(
        GraphItem::from(ord.arena_copy()).get_result(),
        Some(EcmaValue::Number(65.0))
    );
    assert!(GraphItem::from(ord.arena_copy()).is_compile_time());
    let ord_int = CharToAsciiActionItem::new(None, None, alloc_current(clone_id(int_value(65))));
    assert_eq!(
        GraphItem::from(ord_int.arena_copy()).get_result(),
        Some(EcmaValue::Number(54.0))
    );
    assert!(!GraphItem::from(ord_int.arena_copy()).is_compile_time());

    let length = StringLengthActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("a\u{1F600}b"))),
    );
    assert_eq!(
        GraphItem::from(length.arena_copy()).get_result(),
        Some(EcmaValue::Number(4.0))
    );
    assert!(!GraphItem::from(length.arena_copy()).is_compile_time());
}

#[test]
fn as2_typeof_and_mb_length() {
    let typeof_item = TypeOfActionItem::new(None, None, alloc_current(clone_id(str_value("x"))));
    assert_eq!(
        GraphItem::from(typeof_item.arena_copy()).get_result(),
        Some(EcmaValue::Str("string".to_string()))
    );
    assert_eq!(
        render(&GraphItem::from(typeof_item.arena_copy())),
        "typeof \"x\""
    );

    let mb_length =
        MBStringLengthActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(
        render(&GraphItem::from(mb_length.arena_copy())),
        "mblength(5)"
    );
    let wrapped = MBStringLengthActionItem::new(
        None,
        None,
        alloc_current(Box::new(AddActionItem::new(
            None,
            None,
            int_value(1),
            int_value(2),
            true,
        ))),
    );
    assert_eq!(
        render(&GraphItem::from(wrapped.arena_copy())),
        "mblength((1 + 2))"
    );
}

#[test]
fn as2_pre_post_increment_items() {
    let pre_inc = PreIncrementActionItem::new(None, None, int_value(5));
    assert_eq!(
        GraphItem::from(pre_inc.arena_copy()).get_result(),
        Some(EcmaValue::Number(6.0))
    );
    assert_eq!(render(&GraphItem::from(pre_inc.arena_copy())), "++5");
    let pre_dec = PreDecrementActionItem::new(None, None, int_value(5));
    assert_eq!(render(&GraphItem::from(pre_dec.arena_copy())), "--5");

    let inc = IncrementActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(
        GraphItem::from(inc.arena_copy()).get_result(),
        Some(EcmaValue::Number(6.0))
    );
    assert_eq!(render(&GraphItem::from(inc.arena_copy())), "5 + 1");
    let dec = DecrementActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(render(&GraphItem::from(dec.arena_copy())), "5 - 1");

    let mut post_inc =
        PostIncrementActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(
        GraphItem::from(post_inc.arena_copy()).get_result(),
        Some(EcmaValue::Number(5.0))
    );
    assert_eq!(render(&GraphItem::from(post_inc.arena_copy())), "5++");
    assert!(GraphItem::from(post_inc.arena_copy()).has_side_effect());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        post_inc.arena_copy()
    ))));
    assert_eq!(post_inc.get_temp_register(), -1);
    post_inc.set_temp_register(7);
    assert_eq!(post_inc.get_temp_register(), 7);
    let value = post_inc.get_value();
    assert_eq!(render(&must_rc(value)), "5 + 1");
}

#[test]
fn as2_post_decrement_item() {
    let post_dec = PostDecrementActionItem::new(None, None, alloc_current(clone_id(int_value(5))));
    assert_eq!(render(&GraphItem::from(post_dec.arena_copy())), "5--");
    let dec_value = post_dec.get_value();
    assert_eq!(render(&must_rc(dec_value)), "5 - 1");
}

#[test]
fn as2_string_extract_random_and_enumerated() {
    let extract = StringExtractActionItem::new(
        None,
        None,
        str_value("hello"),
        alloc_current(clone_id(int_value(2))),
        alloc_current(clone_id(int_value(3))),
    );
    assert_eq!(
        GraphItem::from(extract.arena_copy()).get_result(),
        Some(EcmaValue::Str("ell".to_string()))
    );
    assert_eq!(
        render(&GraphItem::from(extract.arena_copy())),
        "substring(\"hello\", 2, 3)"
    );

    assert_eq!(
        RandomNumberActionItem::java_get_result(&EcmaValue::Number(0.0)),
        EcmaValue::Number(0.0)
    );
    assert_eq!(
        RandomNumberActionItem::java_get_result(&EcmaValue::Number(1.0)),
        EcmaValue::Number(0.0)
    );
    let rolled = RandomNumberActionItem::java_get_result(&EcmaValue::Number(10.0));
    match rolled {
        EcmaValue::Number(value) => {
            assert!((0.0..10.0).contains(&value), "roll out of range: {value}");
        }
        other => panic!("expected number roll, got {other:?}"),
    }

    let enumerated = EnumeratedValueActionItem::new();
    assert_eq!(
        render(&GraphItem::from(enumerated.arena_copy())),
        "§§enumeration()"
    );
}
