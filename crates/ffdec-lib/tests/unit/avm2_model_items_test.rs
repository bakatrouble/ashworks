// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6c tests: AVM2 value items (formatting, escaping,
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
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;

fn render(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let mut writer = GraphTextWriter::new();
    item.append_to(&mut writer, &local_data);
    writer.to_string()
}

#[test]
fn integer_value_formatting() {
    // Gray color -> hex (Java detectFormat).
    let color = IntegerValueAvm2Item::new(None, None, 0x0011_2233);
    assert_eq!(render(&color), "0x112233");
    // Time: 3600 seconds -> "60 * 60".
    let hour = IntegerValueAvm2Item::new(None, None, 3600);
    assert_eq!(render(&hour), "60 * 60");
    let plain = IntegerValueAvm2Item::new(None, None, 42);
    assert_eq!(render(&plain), "42");
    assert_eq!(plain.get_result(), Some(EcmaValue::Number(42.0)));
    assert_eq!(plain.java_hash_code(), 79 * 3 + 42);
}

#[test]
fn string_value_escaping_and_result() {
    let item = StringAvm2Item::new(None, None, "a\"b\nc");
    assert_eq!(render(&item), "\"a\\\"b\\nc\"");
    assert_eq!(
        item.get_result(),
        Some(EcmaValue::Str("a\"b\nc".to_string()))
    );
    assert!(item.is_compile_time());
}

#[test]
fn scalar_value_items() {
    assert_eq!(render(&BooleanAvm2Item::new(None, None, true)), "true");
    assert_eq!(render(&BooleanAvm2Item::new(None, None, false)), "false");
    assert_eq!(render(&NullAvm2Item::new(None, None)), "null");
    assert_eq!(render(&UndefinedAvm2Item::new(None, None)), "undefined");
    assert_eq!(render(&DoubleValueAvm2Item::new(None, None, 1.5)), "1.5");
    assert_eq!(
        NullAvm2Item::new(None, None).get_result(),
        Some(EcmaValue::Null)
    );
    assert_eq!(
        UndefinedAvm2Item::new(None, None).get_result(),
        Some(EcmaValue::Undefined)
    );
}

#[test]
fn local_reg_naming_and_through_register() {
    let mut local_data = LocalData::new();
    local_data.local_reg_names.insert(2, "myVar".to_string());
    let reg = LocalRegAvm2Item::new(None, None, 2, None, None);
    let mut writer = GraphTextWriter::new();
    reg.append_to(&mut writer, &local_data);
    assert_eq!(writer.to_string(), "myVar");

    let this_reg = LocalRegAvm2Item::new(None, None, 0, None, None);
    let mut writer = GraphTextWriter::new();
    this_reg.append_to(&mut writer, &LocalData::new());
    assert_eq!(writer.to_string(), "this");

    // Unnamed registers use the shipped-default
    // Configuration.registerNameFormat "_loc%d_"
    // (6e-95); named registers print through
    // IdentifiersDeobfuscation.
    let unnamed = LocalRegAvm2Item::new(None, None, 3, None, None);
    let mut writer = GraphTextWriter::new();
    unnamed.append_to(&mut writer, &LocalData::new());
    assert_eq!(writer.to_string(), "_loc3_");

    let mut invalid_named = LocalData::new();
    invalid_named.local_reg_names.insert(4, "9bad".to_string());
    let invalid_reg = LocalRegAvm2Item::new(None, None, 4, None, None);
    let mut writer = GraphTextWriter::new();
    invalid_reg.append_to(&mut writer, &invalid_named);
    assert_eq!(writer.to_string(), "§9bad§");

    // Through-register follows the computed value.
    let computed: Box<dyn GraphTargetItem> = Box::new(NullAvm2Item::new(None, None));
    let reg2 = LocalRegAvm2Item::new(None, None, 5, Some(computed), None);
    let through = reg2.get_through_register();
    assert!(through.as_any().downcast_ref::<NullAvm2Item>().is_some());
    assert_eq!(reg2.get_result(), Some(EcmaValue::Null));

    let mut names: HashMap<i32, String> = HashMap::new();
    names.insert(1, "x".to_string());
    let _ = names;
}

#[test]
fn this_item_rendering() {
    let plain = ThisAvm2Item::new(None, None, None, false, false);
    assert_eq!(render(&plain), "this");
    // Java ThisAVM2Item.getResultAsBoolean == true
    // even though getResult is None here (6e-104).
    assert!(plain.get_result_as_boolean());
    let qualified = ThisAvm2Item::new(
        None,
        None,
        Some(DottedChain::from_parts(&["com.example", "Foo"])),
        false,
        true,
    );
    assert_eq!(render(&qualified), "Foo.this");
    assert_eq!(
        qualified.is_converted_compile_time(),
        qualified.is_basic_object()
    );
}

#[test]
fn dialect_val_to_item_arms() {
    let dialect = Avm2GraphTargetDialect::instance();
    let int_item = dialect.val_to_item(&EcmaValue::Number(7.0));
    assert!(
        int_item
            .as_any()
            .downcast_ref::<IntegerValueAvm2Item>()
            .is_some()
    );
    let double_item = dialect.val_to_item(&EcmaValue::Number(7.5));
    assert!(
        double_item
            .as_any()
            .downcast_ref::<DoubleValueAvm2Item>()
            .is_some()
    );
    let string_item = dialect.val_to_item(&EcmaValue::Str("hi".to_string()));
    assert!(
        string_item
            .as_any()
            .downcast_ref::<StringAvm2Item>()
            .is_some()
    );
    let null_item = dialect.val_to_item(&EcmaValue::Null);
    assert!(null_item.as_any().downcast_ref::<NullAvm2Item>().is_some());
    let undefined_item = dialect.val_to_item(&EcmaValue::Undefined);
    assert!(
        undefined_item
            .as_any()
            .downcast_ref::<UndefinedAvm2Item>()
            .is_some()
    );
}
