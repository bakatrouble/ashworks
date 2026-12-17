// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6c-2 tests: constant-pool name resolution,
//! `FindPropertyAVM2Item` / `ApplyTypeAVM2Item` /
//! `FullMultinameAVM2Item` printing, `formatProperty`
//! paths (incl. shadowed-trait qualifier),
//! `isIdentical` / `mustStayIntact*`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody, Trait};

use ffdec_lib::flash::abc::avm2::avm2_constant_pool::{
    Avm2ConstantPool, KIND_NAMESPACE, KIND_PACKAGE, namespace_kind_to_prefix,
};
use ffdec_lib::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use ffdec_lib::flash::abc::avm2::model::avm2_item::{
    Avm2Item, format_property, items_are_identical, must_stay_intact1, must_stay_intact2,
};
use ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::simple_value::SimpleValue;

/// Pool layout:
/// strings 1="myProp", 2="com.example", 3="", 4="Foo", 5="bar"
/// namespaces 1=(package, "com.example"), 2=(namespace, ""),
///   3=(package, "")
/// multinames 1=QName(ns1,"myProp"), 2=QNameA(ns1,"myProp"),
///   3=QName(ns1,"Foo"), 4=Multiname("myProp",[ns1]),
///   5=QName(ns2,"bar"), 6=TypeName(1,[0,1]), 7=QName(ns3,"Foo")
fn make_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            Vec::new(),
            b"myProp".to_vec(),
            b"com.example".to_vec(),
            Vec::new(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 2), (8, 0), (22, 3)],
        ns_sets: vec![Vec::new(), vec![1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QNameA { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::Multiname { name: 1, ns_set: 1 },
            Multiname::QName { ns: 2, name: 5 },
            Multiname::TypeName {
                name: 1,
                params: vec![0, 1],
            },
            Multiname::QName { ns: 3, name: 4 },
        ],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![
            Method {
                return_type: 0,
                params: Vec::new(),
                name: 0,
                flags: 0,
                optional: Vec::new(),
                param_names: Vec::new(),
            },
            Method {
                return_type: 0,
                params: Vec::new(),
                name: 0,
                flags: 0,
                optional: Vec::new(),
                param_names: Vec::new(),
            },
        ],
        metadata: Vec::new(),
        instances: vec![Instance {
            name: 3,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: Vec::new(),
            init_method: 0,
            traits: vec![Trait {
                name: 1,
                kind: 0,
                slot_or_disp: 1,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        classes: vec![Class {
            init_method: 99,
            traits: Vec::new(),
        }],
        scripts: Vec::new(),
        bodies: Vec::new(),
    }
}

fn make_local_data(abc_rc: &Rc<Abc>) -> LocalData {
    let mut local_data = LocalData::new();
    local_data.abc = Some(abc_rc.clone());
    local_data.constants_avm2 = Some(Rc::new(Avm2ConstantPool::new(abc_rc.clone())));
    local_data
}

fn render(item: &dyn GraphTargetItem, local_data: &LocalData) -> String {
    let mut writer = GraphTextWriter::new();
    item.append_to(&mut writer, local_data);
    writer.as_str().to_string()
}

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
    let name: Box<dyn GraphTargetItem> = Box::new(FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None,
    ));
    let fp = FindPropertyAvm2Item::new(None, None, name);
    assert_eq!(render(&fp, &local_data), "§§findproperty(myProp)");

    let object: Box<dyn GraphTargetItem> =
        Box::new(StringAvm2Item::new(None, None, "Vector".to_string()));
    let apply = ApplyTypeAvm2Item::new(
        None,
        None,
        object,
        vec![
            Box::new(NullAvm2Item::new(None, None)) as Box<dyn GraphTargetItem>,
            Box::new(IntegerValueAvm2Item::new(None, None, 7)),
        ],
    );
    assert_eq!(render(&apply, &local_data), "\"Vector\".<*,7>");
    assert!(fp.is_simple_value());
}

#[test]
fn full_multiname_printing_and_top_level() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let plain = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);
    assert_eq!(render(&plain, &local_data), "myProp");
    let attribute = FullMultinameAvm2Item::new_no_name(true, None, None, 2, None);
    assert_eq!(render(&attribute, &local_data), "@myProp");
    let runtime = FullMultinameAvm2Item::new(
        true,
        None,
        None,
        1,
        None,
        Some(Box::new(StringAvm2Item::new(None, None, "dyn".to_string()))),
    );
    assert_eq!(render(&runtime, &local_data), "[\"dyn\"]");
    let missing = FullMultinameAvm2Item::new_no_name(true, None, None, 99, None);
    assert_eq!(render(&missing, &local_data), "§§multiname(99)");

    let abc = make_abc();
    let top = FullMultinameAvm2Item::new_no_name(true, None, None, 7, None);
    assert!(top.is_top_level("Foo", &abc, &HashMap::new(), &[], &HashSet::new()));
    assert!(!top.is_top_level("Bar", &abc, &HashMap::new(), &[], &HashSet::new()));
    let packaged = FullMultinameAvm2Item::new_no_name(true, None, None, 3, None);
    assert!(!packaged.is_top_level("Foo", &abc, &HashMap::new(), &[], &HashSet::new()));

    assert!(plain.compare_same(&FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None
    )));
    assert!(!plain.compare_same(&FullMultinameAvm2Item::new_no_name(
        true, None, None, 2, None
    )));
}

#[test]
fn format_property_paths() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let property = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);

    // Plain object then property.
    let object = LocalRegAvm2Item::new(None, None, 1, None, None);
    let mut writer = GraphTextWriter::new();
    format_property(&mut writer, &object, &property, &local_data, false, false);
    assert_eq!(writer.as_str(), "reg1.myProp");

    // Null condition operator.
    let mut writer = GraphTextWriter::new();
    format_property(&mut writer, &object, &property, &local_data, false, true);
    assert_eq!(writer.as_str(), "reg1?.myProp");

    // Findproperty object: bare property name.
    let fp_object = FindPropertyAvm2Item::new(
        None,
        None,
        Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        )),
    );
    let mut writer = GraphTextWriter::new();
    format_property(
        &mut writer,
        &fp_object,
        &property,
        &local_data,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "myProp");

    // Integer object gets parentheses.
    let int_object = IntegerValueAvm2Item::new(None, None, 5);
    let mut writer = GraphTextWriter::new();
    format_property(
        &mut writer,
        &int_object,
        &property,
        &local_data,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "(5).myProp");

    // Non-multiname property name uses brackets.
    let dyn_property = StringAvm2Item::new(None, None, "myProp".to_string());
    let mut writer = GraphTextWriter::new();
    format_property(
        &mut writer,
        &object,
        &dyn_property,
        &local_data,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "reg1[\"myProp\"]");
}

#[test]
fn format_property_shadowed_trait_qualifier() {
    let abc_rc = Rc::new(make_abc());
    let mut local_data = make_local_data(&abc_rc);
    local_data.class_index = 0;
    local_data.local_reg_names.insert(3, "myProp".to_string());
    local_data.call_stack.push(Rc::new(MethodBody {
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
        Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        )),
    );
    let property = FullMultinameAvm2Item::new_no_name(true, None, None, 1, None);
    let mut writer = GraphTextWriter::new();
    format_property(
        &mut writer,
        &fp_object,
        &property,
        &local_data,
        false,
        false,
    );
    assert_eq!(writer.as_str(), "this.myProp");
}

#[test]
fn is_identical_and_must_stay_intact() {
    let computed: Box<dyn GraphTargetItem> = Box::new(NullAvm2Item::new(None, None));
    let reg = LocalRegAvm2Item::new(None, None, 2, Some(computed), None);
    let computed_ref: &dyn GraphTargetItem = reg.computed_value.as_ref().unwrap().as_ref();
    assert!(reg.is_identical(computed_ref));
    assert!(items_are_identical(&reg, computed_ref));
    let other_null = NullAvm2Item::new(None, None);
    assert!(!reg.is_identical(&other_null));
    assert!(!must_stay_intact1(&other_null));
    assert!(!must_stay_intact2(&other_null));
}
