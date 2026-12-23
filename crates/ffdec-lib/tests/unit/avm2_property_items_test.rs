// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constant-pool name resolution,
//! `FindPropertyAVM2Item` / `ApplyTypeAVM2Item` /
//! `FullMultinameAVM2Item` printing, `formatProperty`
//! paths (incl. shadowed-trait qualifier),
//! `isIdentical` / `mustStayIntact*`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::MethodBody;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::{
    Avm2ConstantPool, KIND_NAMESPACE, KIND_PACKAGE, namespace_kind_to_prefix,
};
use ffdec_lib::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use ffdec_lib::flash::abc::avm2::model::avm2_item::{
    format_property_tokens, items_are_identical, must_stay_intact1, must_stay_intact2,
};
use ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::ensure_unit;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::{RenderState, SharedContext};
use ffdec_lib::graph::simple_value::SimpleValue;

#[test]
fn constant_pool_name_resolution() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let used: HashSet<String> = HashSet::new();
    assert_eq!(constants.get_multiname_count(), 8);
    assert_eq!(
        constants.multiname_get_name(1, &used, &[], true, false),
        "myProp"
    );
    assert_eq!(
        constants.multiname_get_name(2, &used, &[], true, false),
        "@myProp"
    );
}

#[test]
fn constant_pool_name_resolution_qualified_and_typename() {
    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let used: HashSet<String> = HashSet::new();
    // Qualified-name branch: package multiname listed in
    // fullyQualifiedNames resolves with its namespace.
    let qualified = vec![DottedChain::parse_with_suffix(Some("myProp"))];
    assert_eq!(
        constants.multiname_get_name(1, &used, &qualified, true, false),
        "com.example.myProp"
    );
    assert_eq!(
        constants
            .multiname_get_name_with_namespace(1, &used, false)
            .to_raw_string(),
        "com.example.myProp"
    );
    assert_eq!(constants.multiname_simple_namespace_kind(4), KIND_PACKAGE);
    assert_eq!(
        constants
            .multiname_simple_namespace_name(1)
            .map(|chain| chain.to_raw_string())
            .as_deref(),
        Some("com.example")
    );
    assert_eq!(constants.multiname_single_namespace(4), Some((22, 2)));
    assert_eq!(constants.multiname_namespace_suffix(1), "");
    assert_eq!(
        constants.multiname_get_name(6, &used, &[], true, false),
        "myProp.<*,myProp>"
    );
    assert_eq!(namespace_kind_to_prefix(KIND_PACKAGE), Some("public"));
    assert_eq!(namespace_kind_to_prefix(KIND_NAMESPACE), Some(""));
    assert_eq!(namespace_kind_to_prefix(999), None);
    assert!(constants.multiname_is_attribute(2));
    assert!(!constants.multiname_is_attribute(1));
}

#[test]
fn find_property_and_apply_type_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let name: GraphItem = GraphItem::from(Box::new(FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None,
    )));
    let fp = FindPropertyAvm2Item::new(None, None, alloc_current(name));
    assert_eq!(
        render(&GraphItem::from(fp.arena_copy()), &local_data),
        "§§findproperty(myProp)"
    );

    let object: GraphItem = GraphItem::from(Box::new(StringAvm2Item::new(
        None,
        None,
        "Vector".to_string(),
    )));
    let apply = ApplyTypeAvm2Item::new(
        None,
        None,
        alloc_current(object),
        vec![
            alloc_current(GraphItem::from(NullAvm2Item::new(None, None))),
            alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 7))),
        ],
    );
    assert_eq!(
        render(&GraphItem::from(apply.arena_copy()), &local_data),
        "\"Vector\".<*, 7>"
    );
    assert!(fp.is_simple_value());
}

#[test]
fn full_multiname_printing_and_top_level() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let plain = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);
    assert_eq!(
        render(&GraphItem::from(plain.arena_copy()), &local_data),
        "myProp"
    );
    let attribute = FullMultinameAvm2Item::new_no_name(true, None, None, 2, None);
    assert_eq!(
        render(&GraphItem::from(attribute.arena_copy()), &local_data),
        "@myProp"
    );
    let runtime = FullMultinameAvm2Item::new(
        true,
        None,
        None,
        1,
        None,
        Some(alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "dyn".to_string(),
        )))),
    );
    assert_eq!(
        render(&GraphItem::from(runtime.arena_copy()), &local_data),
        "[\"dyn\"]"
    );
    let missing = FullMultinameAvm2Item::new_no_name(true, None, None, 99, None);
    assert_eq!(
        render(&GraphItem::from(missing.arena_copy()), &local_data),
        "§§multiname(99)"
    );

    let top = FullMultinameAvm2Item::new_no_name(true, None, None, 7, None);
    assert!(top.is_top_level("Foo", &abc_rc, &HashMap::new(), &[], &HashSet::new()));
    assert!(!top.is_top_level("Bar", &abc_rc, &HashMap::new(), &[], &HashSet::new()));
    let packaged = FullMultinameAvm2Item::new_no_name(true, None, None, 3, None);
    assert!(!packaged.is_top_level("Foo", &abc_rc, &HashMap::new(), &[], &HashSet::new()));

    assert!(plain.compare_same(&FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None
    )));
    assert!(!plain.compare_same(&FullMultinameAvm2Item::new_no_name(
        true, None, None, 2, None
    )));
}

/// `format_property_tokens` rendered for the assertions
/// below.
fn format_property(
    object: &GraphItem,
    property: &GraphItem,
    shared: &SharedContext,
    state: &RenderState,
    is_static: bool,
    null_condition: bool,
) -> String {
    let object_id = {
        let (arena, guard) = ensure_unit();
        if let Some(guard) = guard {
            std::mem::forget(guard);
        }
        let mut arena = arena.borrow_mut();
        object.arena_shallow_copy(&mut arena)
    };
    let property_id = {
        let arena = current_arena().expect("unit arena");
        let mut arena = arena.borrow_mut();
        property.arena_shallow_copy(&mut arena)
    };
    format_property_tokens(
        object_id,
        property_id,
        shared,
        state,
        is_static,
        null_condition,
    )
    .render_as3()
}

#[test]
fn format_property_paths() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let property = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);

    // Plain object then property.
    let object = LocalRegAvm2Item::new(None, None, 1, None, None);
    let writer = format_property(
        &GraphItem::from(object.arena_copy()),
        &GraphItem::from(property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "_loc1_.myProp");

    // Null condition operator.
    let writer = format_property(
        &GraphItem::from(object.arena_copy()),
        &GraphItem::from(property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        true,
    );
    assert_eq!(writer.as_str(), "_loc1_?.myProp");

    // Findproperty object: bare property name.
    let fp_object = FindPropertyAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
    );
    let writer = format_property(
        &GraphItem::from(fp_object.arena_copy()),
        &GraphItem::from(property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "myProp");

    // Integer object gets parentheses.
    let int_object = IntegerValueAvm2Item::new(None, None, 5);
    let writer = format_property(
        &GraphItem::from(int_object.arena_copy()),
        &GraphItem::from(property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "(5).myProp");

    // Non-multiname property name uses brackets.
    let dyn_property = StringAvm2Item::new(None, None, "myProp".to_string());
    let writer = format_property(
        &GraphItem::from(object.arena_copy()),
        &GraphItem::from(dyn_property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "_loc1_[\"myProp\"]");
}

#[test]
fn format_property_shadowed_trait_qualifier() {
    let abc_rc = Rc::new(make_abc());
    let mut local_data = make_local_data(&abc_rc);
    local_data.shared.class_index = 0;
    local_data
        .state
        .local_reg_names
        .insert(3, "myProp".to_string());
    local_data.state.call_stack.push(Rc::new(MethodBody {
        method: 1,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    }));
    let fp_object = FindPropertyAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
    );
    let property = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);
    let writer = format_property(
        &GraphItem::from(fp_object.arena_copy()),
        &GraphItem::from(property.arena_copy()),
        &local_data.shared,
        &local_data.state,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "this.myProp");
}

#[test]
fn is_identical_and_must_stay_intact() {
    let computed: GraphItem = GraphItem::from(Box::new(NullAvm2Item::new(None, None)));
    let reg = LocalRegAvm2Item::new(None, None, 2, Some(alloc_current(computed)), None);
    let computed_id = reg.computed_value.expect("computed value");
    let reg_id = alloc_current(Box::new(reg));
    assert!(items_are_identical(reg_id, computed_id));
    let other_null_id = alloc_current(Box::new(NullAvm2Item::new(None, None)));
    assert!(!items_are_identical(reg_id, other_null_id));
    assert!(!must_stay_intact1(alloc_current(Box::new(
        NullAvm2Item::new(None, None)
    ))));
    assert!(!must_stay_intact2(alloc_current(Box::new(
        NullAvm2Item::new(None, None)
    ))));
}
