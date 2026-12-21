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
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;

fn render(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let writer = item.tokens(&local_data).render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Int(number),
    )))
}

fn str_value(text: &str) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Str(text.to_string()),
    )))
}

#[test]
fn as2_unary_conversion_items() {
    let to_number = ToNumberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("12"),
        )),
    );
    assert_eq!(to_number.get_result(), Some(EcmaValue::Number(12.0)));
    assert_eq!(render(&to_number), "Number(\"12\")");

    let to_string = ToStringActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(42),
        )),
    );
    assert_eq!(
        to_string.get_result(),
        Some(EcmaValue::Str("42".to_string()))
    );
    assert_eq!(render(&to_string), "String(42)");

    let to_int = ToIntegerActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Double(3.7),
        ))),
    );
    assert_eq!(to_int.get_result(), Some(EcmaValue::Number(3.0)));

    let chr = AsciiToCharActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(65),
        )),
    );
    assert_eq!(chr.get_result(), Some(EcmaValue::Str("A".to_string())));
    assert_eq!(render(&chr), "chr(65)");

    let ord = CharToAsciiActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("A"),
        )),
    );
    assert_eq!(ord.get_result(), Some(EcmaValue::Number(65.0)));
    assert!(ord.is_compile_time());
    let ord_int = CharToAsciiActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(65),
        )),
    );
    assert_eq!(ord_int.get_result(), Some(EcmaValue::Number(54.0)));
    assert!(!ord_int.is_compile_time());

    let length = StringLengthActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("a\u{1F600}b"),
        )),
    );
    assert_eq!(length.get_result(), Some(EcmaValue::Number(4.0)));
    assert!(!length.is_compile_time());
}

#[test]
fn as2_typeof_and_mb_length() {
    let typeof_item = TypeOfActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("x"),
        )),
    );
    assert_eq!(
        typeof_item.get_result(),
        Some(EcmaValue::Str("string".to_string()))
    );
    assert_eq!(render(&typeof_item), "typeof \"x\"");

    let mb_length = MBStringLengthActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(render(&mb_length), "mblength(5)");
    let wrapped = MBStringLengthActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(AddActionItem::new(
            None,
            None,
            int_value(1),
            int_value(2),
            true,
        ))),
    );
    assert_eq!(render(&wrapped), "mblength((1 + 2))");
}

#[test]
fn as2_pre_post_increment_items() {
    let pre_inc = PreIncrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    );
    assert_eq!(pre_inc.get_result(), Some(EcmaValue::Number(6.0)));
    assert_eq!(render(&pre_inc), "++5");
    let pre_dec = PreDecrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    );
    assert_eq!(render(&pre_dec), "--5");

    let inc = IncrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(inc.get_result(), Some(EcmaValue::Number(6.0)));
    assert_eq!(render(&inc), "5 + 1");
    let dec = DecrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(render(&dec), "5 - 1");

    let mut post_inc = PostIncrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(post_inc.get_result(), Some(EcmaValue::Number(5.0)));
    assert_eq!(render(&post_inc), "5++");
    assert!(post_inc.has_side_effect());
    assert!(is_set_type_action_item(&post_inc));
    assert_eq!(post_inc.get_temp_register(), -1);
    post_inc.set_temp_register(7);
    assert_eq!(post_inc.get_temp_register(), 7);
    let value = post_inc.get_value();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(value)),
        "5 + 1"
    );
}

#[test]
fn as2_post_decrement_item() {
    let post_dec = PostDecrementActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
    );
    assert_eq!(render(&post_dec), "5--");
    let dec_value = post_dec.get_value();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(dec_value)),
        "5 - 1"
    );
}

#[test]
fn as2_string_extract_random_and_enumerated() {
    let extract = StringExtractActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::clone_id(str_value("hello")),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(2),
        )),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(3),
        )),
    );
    assert_eq!(
        extract.get_result(),
        Some(EcmaValue::Str("ell".to_string()))
    );
    assert_eq!(render(&extract), "substring(\"hello\",2,3)");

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
    assert_eq!(render(&enumerated), "§§enumeration()");
}
