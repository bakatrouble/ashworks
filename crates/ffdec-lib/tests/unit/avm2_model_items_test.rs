// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2 value items (formatting, escaping,
//! results), `LocalRegAVM2Item` naming/through-register,
//! `ThisAVM2Item`, and dialect `val_to_item` arms.

use std::collections::HashMap;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use ffdec_lib::flash::abc::avm2::model::boolean_avm2_item::BooleanAvm2Item;
use ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};
use ffdec_lib::graph::unit_arena::must_rc;

fn render(item: &GraphItem) -> String {
    let local_data = LocalDataParts::new();
    let writer = item
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    writer.clone()
}

#[test]
fn integer_value_formatting() {
    // Gray color -> hex (Java detectFormat).
    let color = IntegerValueAvm2Item::new(None, None, 0x0011_2233);
    assert_eq!(render(&GraphItem::from(color.arena_copy())), "0x112233");
    // Time: 3600 seconds -> "60 * 60".
    let hour = IntegerValueAvm2Item::new(None, None, 3600);
    assert_eq!(render(&GraphItem::from(hour.arena_copy())), "60 * 60");
    let plain = IntegerValueAvm2Item::new(None, None, 42);
    assert_eq!(render(&GraphItem::from(plain.arena_copy())), "42");
    assert_eq!(
        GraphItem::from(plain.arena_copy()).get_result(),
        Some(EcmaValue::Number(42.0))
    );
    assert_eq!(plain.java_hash_code(), 79 * 3 + 42);
}

#[test]
fn string_value_escaping_and_result() {
    let item = StringAvm2Item::new(None, None, "a\"b\nc");
    assert_eq!(
        render(&GraphItem::from(item.arena_copy())),
        "\"a\\\"b\\nc\""
    );
    assert_eq!(
        GraphItem::from(item.arena_copy()).get_result(),
        Some(EcmaValue::Str("a\"b\nc".to_string()))
    );
    assert!(GraphItem::from(item.arena_copy()).is_compile_time());
}

#[test]
fn scalar_value_items() {
    assert_eq!(
        render(&GraphItem::from(BooleanAvm2Item::new(None, None, true))),
        "true"
    );
    assert_eq!(
        render(&GraphItem::from(BooleanAvm2Item::new(None, None, false))),
        "false"
    );
    assert_eq!(
        render(&GraphItem::from(NullAvm2Item::new(None, None))),
        "null"
    );
    assert_eq!(
        render(&GraphItem::from(UndefinedAvm2Item::new(None, None))),
        "undefined"
    );
    assert_eq!(
        render(&GraphItem::from(DoubleValueAvm2Item::new(None, None, 1.5))),
        "1.5"
    );
    assert_eq!(
        GraphItem::from(NullAvm2Item::new(None, None)).get_result(),
        Some(EcmaValue::Null)
    );
    assert_eq!(
        GraphItem::from(UndefinedAvm2Item::new(None, None)).get_result(),
        Some(EcmaValue::Undefined)
    );
}

#[test]
fn local_reg_naming_and_through_register() {
    let mut local_data = LocalDataParts::new();
    local_data
        .state
        .local_reg_names
        .insert(2, "myVar".to_string());
    let reg = LocalRegAvm2Item::new(None, None, 2, None, None);
    let writer = GraphItem::from(reg.arena_copy())
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    assert_eq!(writer.clone(), "myVar");

    let this_reg = LocalRegAvm2Item::new(None, None, 0, None, None);
    let writer = GraphItem::from(this_reg.arena_copy())
        .tokens(&SharedContext::new(), &RenderState::new())
        .render_as3();
    assert_eq!(writer.clone(), "this");

    // Unnamed registers use the shipped-default
    // Configuration.registerNameFormat "_loc%d_"
    // (6e-95); named registers print through
    // IdentifiersDeobfuscation.
    let unnamed = LocalRegAvm2Item::new(None, None, 3, None, None);
    let writer = GraphItem::from(unnamed.arena_copy())
        .tokens(&SharedContext::new(), &RenderState::new())
        .render_as3();
    assert_eq!(writer.clone(), "_loc3_");

    let mut invalid_named = LocalDataParts::new();
    invalid_named
        .state
        .local_reg_names
        .insert(4, "9bad".to_string());
    let invalid_reg = LocalRegAvm2Item::new(None, None, 4, None, None);
    let writer = GraphItem::from(invalid_reg.arena_copy())
        .tokens(&invalid_named.shared, &invalid_named.state)
        .render_as3();
    assert_eq!(writer.clone(), "§9bad§");

    // Through-register follows the computed value.
    let computed: GraphItem = GraphItem::from(Box::new(NullAvm2Item::new(None, None)));
    let reg2 = LocalRegAvm2Item::new(None, None, 5, Some(alloc_current(computed)), None);
    let through = GraphItem::from(reg2.arena_copy())
        .get_through_register(alloc_current(Box::new(reg2.arena_copy())));
    let through_rc = must_rc(through);
    assert!(through_rc.as_item::<NullAvm2Item>().is_some());
    assert_eq!(
        GraphItem::from(reg2.arena_copy()).get_result(),
        Some(EcmaValue::Null)
    );

    let mut names: HashMap<i32, String> = HashMap::new();
    names.insert(1, "x".to_string());
    let _ = names;
}

#[test]
fn this_item_rendering() {
    let plain = ThisAvm2Item::new(None, None, None, false, false);
    assert_eq!(render(&GraphItem::from(plain.arena_copy())), "this");
    // Java ThisAVM2Item.getResultAsBoolean == true
    // even though getResult is None here (6e-104).
    assert!(GraphItem::from(plain.arena_copy()).get_result_as_boolean());
    let qualified = ThisAvm2Item::new(
        None,
        None,
        Some(DottedChain::from_parts(&["com.example", "Foo"])),
        false,
        true,
    );
    assert_eq!(render(&GraphItem::from(qualified.arena_copy())), "Foo.this");
    assert_eq!(
        GraphItem::from(qualified.arena_copy()).is_converted_compile_time(),
        qualified.is_basic_object()
    );
}

#[test]
fn dialect_val_to_item_arms() {
    fn is_variant<T: 'static>(id: ItemId) -> bool {
        with_item(id, |item| item.as_item::<T>().is_some()).unwrap_or_default()
    }
    let dialect = Avm2GraphTargetDialect::instance();
    let int_item = dialect.val_to_item(&EcmaValue::Number(7.0));
    assert!(is_variant::<IntegerValueAvm2Item>(int_item));
    let double_item = dialect.val_to_item(&EcmaValue::Number(7.5));
    assert!(is_variant::<DoubleValueAvm2Item>(double_item));
    let string_item = dialect.val_to_item(&EcmaValue::Str("hi".to_string()));
    assert!(is_variant::<StringAvm2Item>(string_item));
    let null_item = dialect.val_to_item(&EcmaValue::Null);
    assert!(is_variant::<NullAvm2Item>(null_item));
    let undefined_item = dialect.val_to_item(&EcmaValue::Undefined);
    assert!(is_variant::<UndefinedAvm2Item>(undefined_item));
}
