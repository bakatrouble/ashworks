// SPDX-License-Identifier: LGPL-3.0-or-later
//! Convert/Coerce display suppression
//! and results, SetLocal printing/hideValue/compound.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY};
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn string_item(value: &str) -> Box<dyn GraphTargetItem> {
    Box::new(StringAvm2Item::new(None, None, value.to_string()))
}

fn type_box(type_item: TypeItem) -> Box<dyn GraphTargetItem> {
    Box::new(type_item)
}

#[test]
fn convert_display_suppression_and_results() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    // int -> int: suppressed.
    let same = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    assert_eq!(render(&same, &local_data), "5");
    assert_eq!(same.get_result(), Some(EcmaValue::Number(5.0)));

    // String -> int: displayed.
    let conv = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(string_item("7")),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    assert_eq!(render(&conv, &local_data), "int(\"7\")");
    assert_eq!(conv.get_result(), Some(EcmaValue::Number(7.0)));

    // Number conversion result.
    let num = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(string_item("2.5")),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::number())),
    );
    assert_eq!(num.get_result(), Some(EcmaValue::Number(2.5)));

    // uint of negative int literal: displayed, result wraps.
    let uint_conv = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(-1)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::uint())),
    );
    assert_eq!(render(&uint_conv, &local_data), "uint(-1)");
    assert_eq!(
        uint_conv.get_result(),
        Some(EcmaValue::Number(4_294_967_295.0))
    );

    // uint of positive int literal: suppressed (int literal path).
    let uint_pos = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::uint())),
    );
    assert_eq!(render(&uint_pos, &local_data), "3");

    assert!(conv.has_return_value());
    assert!(conv.needs_semicolon());
}

#[test]
fn coerce_display_suppression_results_and_return_type() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    // "*" type: never displayed.
    let star = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::from_name(Some("*")))),
    );
    assert_eq!(render(&star, &local_data), "5");

    // String type: never displayed (Java behavior).
    let string_coerce = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::string())),
    );
    assert_eq!(render(&string_coerce, &local_data), "5");
    assert_eq!(
        string_coerce.get_result(),
        Some(EcmaValue::Str("5".to_string()))
    );

    // int -> int: suppressed; non-int type name shown for others.
    let int_coerce = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    assert_eq!(render(&int_coerce, &local_data), "5");

    let shown = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(string_item("x")),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    assert_eq!(render(&shown, &local_data), "int(\"x\")");

    // return_type: TypeItem passes through; other items become TypeItem by name.
    let by_name = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::from_name(Some("Foo")))),
    );
    let return_type = by_name.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        by_name.arena_copy(),
    )));
    let name = render(
        &**ffdec_lib::graph::unit_arena::must_rc(return_type),
        &local_data,
    );
    assert_eq!(name, "Foo");
}

#[test]
fn set_local_printing_hide_value_and_compound() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let plain = SetLocalAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
        None,
    );
    assert_eq!(render(&plain, &local_data), "_loc2_ = 5");
    assert!(plain.has_side_effect());
    assert!(!plain.has_return_value());

    let mut hidden = SetLocalAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
        None,
    );
    hidden.hide_value = true;
    assert_eq!(render(&hidden, &local_data), "_loc2_");
    assert_eq!(hidden.get_precedence(), PRECEDENCE_PRIMARY);

    let mut compound = SetLocalAvm2Item::new(None, None, 2, None, None);
    compound.set_compound_operator(Some("+".to_string()));
    compound.set_compound_value(Some(ffdec_lib::graph::item_arena::alloc_current(int_item(
        7,
    ))));
    assert_eq!(render(&compound, &local_data), "_loc2_ += 7");
    assert_eq!(compound.get_compound_operator(), Some("+"));

    // get_object mints the matching local-reg item.
    let object = plain.get_object();
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(object),
            &local_data
        ),
        "_loc2_"
    );
}

#[test]
fn dialect_copy_coerce_rewraps_convert_and_coerce() {
    use ffdec_lib::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
    use ffdec_lib::graph::graph_target_dialect::GraphTargetDialect;

    let dialect = Avm2GraphTargetDialect;
    // Convert arm: new value re-wrapped as Convert.
    let convert = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    let convert_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(convert));
    let copied = dialect.copy_coerce(
        convert_id,
        ffdec_lib::graph::item_arena::alloc_current(int_item(9)),
    );
    assert!(
        ffdec_lib::graph::item_arena::with_item(copied, |item| item
            .as_any()
            .downcast_ref::<ConvertAvm2Item>()
            .is_some())
        .unwrap_or_default(),
        "convert copy must stay Convert"
    );
    // Coerce arm: new value re-wrapped as Coerce.
    let coerce = CoerceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        ffdec_lib::graph::item_arena::alloc_current(type_box(TypeItem::int())),
    );
    let coerce_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(coerce));
    let copied = dialect.copy_coerce(
        coerce_id,
        ffdec_lib::graph::item_arena::alloc_current(int_item(9)),
    );
    assert!(
        ffdec_lib::graph::item_arena::with_item(copied, |item| item
            .as_any()
            .downcast_ref::<CoerceAvm2Item>()
            .is_some())
        .unwrap_or_default(),
        "coerce copy must stay Coerce"
    );
    // Other items: identity (new value returned as-is).
    let plain_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(
        IntegerValueAvm2Item::new(None, None, 5),
    ));
    let copied = dialect.copy_coerce(
        plain_id,
        ffdec_lib::graph::item_arena::alloc_current(int_item(9)),
    );
    assert!(
        ffdec_lib::graph::item_arena::with_item(copied, |item| item
            .as_any()
            .downcast_ref::<IntegerValueAvm2Item>()
            .is_some())
        .unwrap_or_default(),
        "plain copy stays plain"
    );
}
