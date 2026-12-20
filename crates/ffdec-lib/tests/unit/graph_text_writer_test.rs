// SPDX-License-Identifier: LGPL-3.0-or-later
//! GraphTextWriter span recording tests
//! offset frames record merged
//! instruction spans per append chunk;
//! no-hilight appends never record; nested
//! frames resolve to the innermost frame.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::flash::helpers::hilight::highlight_data::HighlightData;

fn data_with_index(index: i64) -> Rc<RefCell<Option<HighlightData>>> {
    Rc::new(RefCell::new(Some(HighlightData {
        index,
        ..HighlightData::default()
    })))
}

#[test]
fn offset_spans_record_merged_data_per_chunk() {
    let mut writer = GraphTextWriter::new();
    writer.start_offset(data_with_index(7));
    writer.append("hello");
    writer.append_no_hilight("X");
    let extra = HighlightData {
        local_name: Some("loc".to_string()),
        ..HighlightData::default()
    };
    writer.append_with_data("!", &extra);
    writer.end_offset();
    writer.append("tail");

    assert_eq!(writer.as_str(), "helloX!tail");
    let spans = writer.highlight_spans();
    assert_eq!(spans.len(), 2, "only framed appends record: {spans:?}");
    assert_eq!((spans[0].start, spans[0].len), (0, 5));
    assert_eq!(spans[0].data.index, 7);
    assert_eq!((spans[1].start, spans[1].len), (6, 1));
    assert_eq!(spans[1].data.index, 7, "frame data merged into span");
    assert_eq!(
        spans[1].data.local_name.as_deref(),
        Some("loc"),
        "call data merged"
    );
}

#[test]
fn nested_frames_use_innermost_and_live_mutation() {
    let mut writer = GraphTextWriter::new();
    writer.start_offset(data_with_index(1));
    writer.append("a");
    let inner = data_with_index(2);
    writer.start_offset(inner.clone());
    // Java passes HighlightData by reference: a
    // mutation after startOffset is visible to
    // spans recorded later in the same frame.
    inner.borrow_mut().as_mut().expect("inner data").local_name = Some("dyn".to_string());
    writer.append("b");
    writer.end_offset();
    writer.append("c");
    writer.end_offset();

    let spans = writer.highlight_spans();
    assert_eq!(spans.len(), 3, "{spans:?}");
    assert_eq!(spans[0].data.index, 1);
    assert_eq!(spans[1].data.index, 2, "innermost frame wins");
    assert_eq!(
        spans[1].data.local_name.as_deref(),
        Some("dyn"),
        "live mutation visible"
    );
    assert_eq!(spans[2].data.index, 1, "outer frame restored after pop");
}

#[test]
fn not_item_boolean_elision_and_filter_coerce() {
    use ffdec_lib::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::local_data::LocalData;
    use ffdec_lib::graph::model::not_item::NotItem;

    let mut local_data = LocalData::new();
    local_data.abc = Some(Rc::new(ash_abc_core::structured::Abc {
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
    let value = || Box::new(IntegerValueAvm2Item::new(None, None, 42)) as Box<dyn GraphTargetItem>;
    let not = NotItem::new(
        None,
        None,
        None,
        Box::new(NotItem::new(None, None, None, value())),
    );
    let mut plain = GraphTextWriter::new();
    not.append_to(&mut plain, &local_data);
    assert!(
        plain.as_str().starts_with("!!"),
        "plain double negation: {plain:?}"
    );

    let mut coerced = GraphTextWriter::new();
    not.to_string_with(&mut coerced, &local_data, "Boolean", false);
    assert!(
        !coerced.as_str().starts_with('!'),
        "Boolean coerce elides nested NOT: {coerced:?}"
    );
    assert!(
        coerced.as_str().contains("42"),
        "inner value printed: {coerced:?}"
    );

    let filter = FilterAvm2Item::new(
        None,
        None,
        value(),
        Box::new(ffdec_lib::graph::type_item::TypeItem::from_name(Some(
            "Function",
        ))),
    );
    let mut filtered = GraphTextWriter::new();
    filter.append_to(&mut filtered, &local_data);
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
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::local_data::LocalData;

    let local_data = LocalData::new();
    let reg = LocalRegAvm2Item::new(None, None, 3, None, None);
    let mut writer = GraphTextWriter::new();
    reg.append_to(&mut writer, &local_data);
    let printed = writer.as_str().to_string();
    assert_eq!(
        reg.base()
            .src_data_snapshot()
            .and_then(|data| data.local_name),
        Some(printed.clone()),
        "LocalReg src-data localName recorded"
    );

    let direct = DirectValueActionItem::new_value(PushValue::Register(RegisterNumber {
        number: 2,
        name: None,
    }));
    let mut writer2 = GraphTextWriter::new();
    direct.append_to(&mut writer2, &local_data);
    let snapshot = direct.base().src_data_snapshot().expect("src-data created");
    assert_eq!(
        snapshot.reg_index, 2,
        "register index recorded: {snapshot:?}"
    );
    assert!(
        snapshot.local_name.is_some(),
        "register name recorded: {snapshot:?}"
    );
}

#[test]
fn funnel_records_item_span() {
    use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::local_data::LocalData;

    let item = IntegerValueAvm2Item::new(None, None, 42);
    item.base().src_data_mut().index = 42;
    let mut writer = GraphTextWriter::new();
    let local_data = LocalData::new();
    item.to_string_with(&mut writer, &local_data, "", false);
    let spans = writer.highlight_spans();
    assert!(!spans.is_empty(), "funnel records spans: {writer:?}");
    assert!(
        spans.iter().all(|span| span.data.index == 42),
        "item src-data flows into spans: {spans:?}"
    );
}
