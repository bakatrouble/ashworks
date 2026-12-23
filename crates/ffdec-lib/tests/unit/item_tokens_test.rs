// SPDX-License-Identifier: LGPL-3.0-or-later
//! Item token-tree printing funnel tests (highlight
//! span recording was dropped with the writer
//! migration: no production reader).

use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::type_item::TypeItem;
use std::rc::Rc;

#[test]
fn not_item_boolean_elision_and_filter_coerce() {
    use ffdec_lib::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use ffdec_lib::graph::item_enum::GraphItem;
    use ffdec_lib::graph::model::local_data::LocalDataParts;
    use ffdec_lib::graph::model::not_item::NotItem;

    let mut local_data = LocalDataParts::new();
    local_data.shared.abc = Some(Rc::new(ash_abc_core::structured::Abc {
        minor: 16,
        major: 46,
        pool: ash_abc_core::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![],
            namespaces: vec![],
            ns_sets: vec![],
            multinames: vec![],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    }));
    let value = || GraphItem::from(IntegerValueAvm2Item::new(None, None, 42));
    let not = NotItem::new(
        None,
        None,
        None,
        alloc_current(Box::new(NotItem::new(
            None,
            None,
            None,
            alloc_current(value()),
        ))),
    );
    let plain = GraphItem::from(not.arena_copy())
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    assert!(
        plain.as_str().starts_with("!!"),
        "plain double negation: {plain:?}"
    );

    let coerced = GraphItem::from(not.arena_copy())
        .tokens_try_with(
            alloc_current(Box::new(not.arena_copy())),
            &local_data.shared,
            &local_data.state,
            "Boolean",
            false,
        )
        .render_as3();
    assert!(
        !coerced.starts_with('!'),
        "Boolean coerce elides nested NOT: {coerced:?}"
    );
    assert!(coerced.contains("42"), "inner value printed: {coerced:?}");

    let filter = FilterAvm2Item::new(
        None,
        None,
        alloc_current(value()),
        alloc_current(Box::new(TypeItem::from_name(Some("Function")))),
    );
    let filtered = GraphItem::from(filter.arena_copy())
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    assert!(
        filtered.as_str().contains(".(") && filtered.as_str().contains("Boolean("),
        "Function-typed filter expression Boolean-coerced: {filtered:?}"
    );
}

#[test]
fn local_reg_and_direct_value_record_src_data() {
    use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
    use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
    use ffdec_lib::graph::item_enum::GraphItem;
    use ffdec_lib::graph::model::local_data::LocalDataParts;

    let local_data = LocalDataParts::new();
    let reg = LocalRegAvm2Item::new(None, None, 3, None, None);
    let writer = GraphItem::from(reg.arena_copy())
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    let printed = writer.as_str().to_string();
    assert_eq!(
        GraphItem::from(reg.arena_copy())
            .base()
            .src_data_snapshot()
            .and_then(|data| data.local_name),
        Some(printed.clone()),
        "LocalReg src-data localName recorded"
    );

    let direct = DirectValueActionItem::new_value(PushValue::Register(RegisterNumber {
        number: 2,
        name: None,
    }));
    let _writer2 = GraphItem::from(direct.arena_copy())
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
    let snapshot = GraphItem::from(direct.arena_copy())
        .base()
        .src_data_snapshot()
        .expect("src-data created");
    assert_eq!(
        snapshot.reg_index, 2,
        "register index recorded: {snapshot:?}"
    );
    assert!(
        snapshot.local_name.is_some(),
        "register name recorded: {snapshot:?}"
    );
}
