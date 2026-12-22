// SPDX-License-Identifier: LGPL-3.0-or-later
//! `NumberContext` packing/defaults,
//! `LocalDataArea` clear/debug, `AVM2FinalProcessLocalData`
//! usage lookup, and the AVM2 dialect basics.

use std::collections::HashMap;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_final_process_local_data::Avm2FinalProcessLocalData;
use ffdec_lib::flash::abc::avm2::avm2_runtime::Avm2Runtime;
use ffdec_lib::flash::abc::avm2::avm2_runtime_info::Avm2RuntimeInfo;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;
use ffdec_lib::flash::abc::avm2::number_context::{
    NumberContext, ROUND_HALF_EVEN, USE_DECIMAL, USE_NUMBER,
};
use ffdec_lib::graph::fast_hasher::FastHashMap;
use ffdec_lib::graph::fast_hasher::FastHashSet;
use ffdec_lib::graph::fast_hasher::fast_hash_map;
use ffdec_lib::graph::fast_hasher::fast_hash_set;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::true_item::TrueItem;

#[test]
fn number_context_param_roundtrip() {
    let default = NumberContext::default();
    assert!(default.is_default());
    assert_eq!(default.to_param(), USE_NUMBER | (ROUND_HALF_EVEN << 3));

    let packed = NumberContext::new(USE_DECIMAL, 10, 6);
    let unpacked = NumberContext::from_param(packed.to_param());
    assert_eq!(unpacked, packed);

    // Precision 0 with Number/decimal means 34 (Java ctor).
    assert_eq!(NumberContext::from_param(USE_NUMBER).get_precision(), 34);

    let mut ctx = NumberContext::default();
    ctx.set_precision(99);
    assert_eq!(ctx.get_precision(), 34);
    ctx.set_usage(99);
    assert_eq!(ctx.get_usage(), USE_NUMBER);
    ctx.set_rounding(-1);
    assert_eq!(ctx.get_rounding(), ROUND_HALF_EVEN);
    assert_eq!(NumberContext::usage_to_name(99), "Number");
    assert_eq!(NumberContext::rounding_to_name(-1), "HALF_EVEN");
    assert!(NumberContext::default().to_string().contains("HALF_EVEN"));
}

#[test]
fn local_data_area_clear_and_runtime() {
    let mut area = LocalDataArea::new();
    area.operand_stack.push(EcmaValue::Bool(true));
    area.local_registers.insert(1, EcmaValue::Number(2.0));
    area.jump = Some(7);
    area.clear();
    assert!(area.operand_stack.is_empty());
    assert!(area.local_registers.is_empty());
    assert_eq!(area.jump, None);
    assert_eq!(area.get_runtime(), Avm2Runtime::Unknown);
    assert!(!area.is_debug());
    area.runtime_info = Some(Avm2RuntimeInfo::new(Avm2Runtime::AdobeFlash, 0, true));
    assert_eq!(area.get_runtime(), Avm2Runtime::AdobeFlash);
    assert!(area.is_debug());
    assert_eq!(area.get_domain_memory().len(), 1024);
}

#[test]
fn avm2_final_process_usages() {
    let mut usages: FastHashMap<i32, FastHashSet<i32>> = fast_hash_map();
    let mut expected = fast_hash_set();
    expected.insert(7);
    expected.insert(9);
    usages.insert(5, expected.clone());
    let data = Avm2FinalProcessLocalData::new(Vec::new(), HashMap::new(), usages, Vec::new());
    assert_eq!(data.get_set_local_usages(5), expected);
    assert!(data.get_set_local_usages(1).is_empty());
}

#[test]
fn avm2_dialect_basics() {
    let dialect = Avm2GraphTargetDialect::instance();
    assert_eq!(dialect.get_name(), "AVM2");
    assert!(dialect.does_allow_multilevel_breaks());
    let true_item = dialect.val_to_item(&EcmaValue::Bool(true));
    assert!(
        with_item(true_item, |item| item
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some())
        .unwrap_or_default()
    );
    let false_item = dialect.val_to_item(&EcmaValue::Bool(false));
    assert!(
        with_item(false_item, |item| item
            .as_any()
            .downcast_ref::<FalseItem>()
            .is_some())
        .unwrap_or_default()
    );
}
