// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-88 tests: collection converter
//! recognition + name helpers over hand-built
//! graph items. The bytecode end-to-end tests
//! live in `initializer_analysis_e2e_test`.

use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::Abc;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use ffdec_lib::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::in_avm2_item::InAvm2Item;
use ffdec_lib::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::name_value_pair::NameValuePair;
use ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::flash::xfl::component_collection::ComponentCollectionResult;
use ffdec_lib::flash::xfl::component_definition::ComponentParameter;
use ffdec_lib::flash::xfl::initializer_analysis::{instance_name, item_name, qualified_name};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::while_item::WhileItem;

fn full_mn(index: i32) -> Box<dyn GraphTargetItem> {
    Box::new(FullMultinameAvm2Item::new(
        false, None, None, index, None, None,
    ))
}

fn full_mn_resolved(index: i32, resolved: &str) -> Box<dyn GraphTargetItem> {
    Box::new(FullMultinameAvm2Item::new(
        false,
        None,
        None,
        index,
        Some(resolved.to_string()),
        None,
    ))
}

fn local(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn string_item(text: &str) -> Box<dyn GraphTargetItem> {
    Box::new(StringAvm2Item::new(None, None, text.to_string()))
}

fn name_pool() -> Rc<Abc> {
    // strings: 1=fl.data 2=DataProvider 3=enabled
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"fl.data".to_vec(),
            b"DataProvider".to_vec(),
            b"enabled".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

#[test]
fn name_helpers() {
    let abc = name_pool();
    let pool = Avm2ConstantPool::new(abc.clone());
    assert_eq!(qualified_name(&pool, 1), "fl.data.DataProvider");
    // FullMultiname with a String name item wins over resolved.
    let with_string_name = FullMultinameAvm2Item::new(
        false,
        None,
        None,
        2,
        Some("ignored".to_string()),
        Some(string_item("enabled")),
    );
    assert_eq!(item_name(&with_string_name), Some("enabled".to_string()));
    let resolved = full_mn_resolved(2, "enabled");
    assert_eq!(item_name(resolved.as_ref()), Some("enabled".to_string()));
    assert_eq!(item_name(local(1).as_ref()), None);
    // this.<name>
    let get = GetPropertyAvm2Item::new(
        None,
        None,
        Box::new(ThisAvm2Item::new(None, None, None, false, false)),
        full_mn_resolved(2, "comp"),
        None,
        None,
        false,
    );
    assert_eq!(instance_name(&get), Some("comp".to_string()));
    let not_this = GetPropertyAvm2Item::new(
        None,
        None,
        local(0),
        full_mn_resolved(2, "comp"),
        None,
        None,
        false,
    );
    assert_eq!(instance_name(&not_this), None);
}

fn pair(name: &str, value: Box<dyn GraphTargetItem>) -> NameValuePair {
    NameValuePair::new(string_item(name), Some(value))
}

fn ls(reg: i32, value: Box<dyn GraphTargetItem>) -> Box<dyn GraphTargetItem> {
    Box::new(DeclarationAvm2Item::new_without_type(Box::new(
        SetLocalAvm2Item::new(None, None, reg, Some(value), None),
    )))
}

fn construct_prop(multiname: i32) -> Box<dyn GraphTargetItem> {
    Box::new(ConstructPropAvm2Item::new(
        None,
        None,
        Box::new(FindPropertyAvm2Item::new(None, None, full_mn(multiname))),
        full_mn(multiname),
        Vec::new(),
        None,
        false,
    ))
}

fn mn_with_local_name(index: i32, reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(FullMultinameAvm2Item::new(
        true,
        None,
        None,
        index,
        None,
        Some(local(reg)),
    ))
}

#[test]
#[allow(clippy::too_many_lines, reason = "hand-built item fixture")]
fn collection_read_and_serialize() {
    // Multinames: 1=DataProvider 2=SimpleCollectionItem
    // 3=length 4=addItem (plain indexes; names unresolved
    // locally — propertyName checks use item_name for the
    // "length"/"addItem" displays via resolved names).
    let abc = Rc::new(Abc {
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"fl.data".to_vec(),
                b"DataProvider".to_vec(),
                b"SimpleCollectionItem".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 1, name: 3 },
            ],
        },
        ..name_pool().as_ref().clone()
    });
    let pool = Avm2ConstantPool::new(abc);
    let provider_new = construct_prop(1);
    let row1 = Box::new(NewObjectAvm2Item::new(
        None,
        None,
        vec![
            pair("label", string_item("One")),
            pair("data", Box::new(DoubleValueAvm2Item::new(None, None, 1.5))),
        ],
    ));
    let row2 = Box::new(NewObjectAvm2Item::new(
        None,
        None,
        vec![
            pair("label", string_item("Two")),
            pair("data", string_item("x")),
        ],
    ));
    let length_mn = full_mn_resolved(3, "length");
    let add_mn = full_mn_resolved(3, "addItem");
    let items: Vec<Box<dyn GraphTargetItem>> = vec![
        ls(1, provider_new),
        ls(
            2,
            Box::new(NewArrayAvm2Item::new(None, None, vec![row1, row2])),
        ),
        ls(3, Box::new(IntegerValueAvm2Item::new(None, None, 0))),
        Box::new(WhileItem::new(
            None,
            None,
            None,
            Loop::new(1, None, None),
            Some(vec![Box::new(LtAvm2Item::new(
                None,
                None,
                local(3),
                Box::new(GetPropertyAvm2Item::new(
                    None,
                    None,
                    local(2),
                    length_mn,
                    None,
                    None,
                    false,
                )),
            ))]),
            Some(vec![
                ls(4, construct_prop(2)),
                ls(
                    5,
                    Box::new(GetPropertyAvm2Item::new(
                        None,
                        None,
                        local(2),
                        mn_with_local_name(3, 3),
                        None,
                        None,
                        false,
                    )),
                ),
                Box::new(ForInAvm2Item::new(
                    None,
                    None,
                    Loop::new(2, None, None),
                    Box::new(InAvm2Item::new(None, None, local(6), local(5))),
                    Some(vec![Box::new(SetPropertyAvm2Item::new(
                        None,
                        None,
                        local(4),
                        mn_with_local_name(3, 6),
                        Some(Box::new(GetPropertyAvm2Item::new(
                            None,
                            None,
                            local(5),
                            mn_with_local_name(3, 6),
                            None,
                            None,
                            false,
                        ))),
                        None,
                        None,
                        false,
                    ))]),
                )),
                Box::new(CallPropertyAvm2Item::new(
                    None,
                    None,
                    false,
                    local(1),
                    add_mn,
                    vec![local(4)],
                    None,
                    false,
                )),
                Box::new(IncLocalAvm2Item::new(None, None, 3, None)),
            ]),
        )),
        Box::new(SetPropertyAvm2Item::new(
            None,
            None,
            string_item("target"),
            full_mn(3),
            Some(local(1)),
            None,
            None,
            false,
        )),
    ];
    let result =
        ComponentCollectionResult::read(&pool, &items, 0).expect("collection loop recognized");
    assert_eq!(
        result.provider_class.as_deref(),
        Some("fl.data.DataProvider")
    );
    assert_eq!(
        result.item_class.as_deref(),
        Some("fl.data.SimpleCollectionItem")
    );
    assert_eq!(result.rows.len(), 2);
    let schema = ComponentParameter {
        id: "dataProvider".to_string(),
        parameter_type: "Collection".to_string(),
        default_value: "fl.data.DataProvider, fl.data.SimpleCollectionItem, item, 0, 0".to_string(),
        attributes: std::collections::BTreeMap::new(),
    };
    assert_eq!(
        result.serialize(&schema).as_deref(),
        Some(
            "fl.data.DataProvider, fl.data.SimpleCollectionItem, item, 2, \
             label, 5, , , data, 5, , , 2, One, 1.5, Two, x"
        )
    );
    // Out-of-range start and wrong schema type decline.
    assert!(ComponentCollectionResult::read(&pool, &items, 1).is_none());
    let wrong_schema = ComponentParameter {
        parameter_type: "String".to_string(),
        ..schema.clone()
    };
    assert_eq!(result.serialize(&wrong_schema), None);
}
