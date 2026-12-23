// SPDX-License-Identifier: LGPL-3.0-or-later
//! `NextName`/`NextValue`,
//! `GetLex`, `GetDescendants`, `GetProperty`,
//! `SetProperty`, `InitProperty` items.

use ash_ast::as2::ast::BinaryOperator;
use ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2ItemInputs;
use ffdec_lib::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2ItemInputs;
use ffdec_lib::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2ItemInputs;
use std::collections::HashSet;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::model::avm2_item::{must_stay_intact1, must_stay_intact2};
use ffdec_lib::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::unbounded_type_item::UnboundedTypeItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::unit_arena::must_rc;

/// Wrap a concrete item value as a `GraphItem`.
fn boxed(item: impl Into<GraphItem>) -> GraphItem {
    item.into()
}

#[test]
fn next_name_value_printing_and_intact() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let make_index = || -> GraphItem { boxed(IntegerValueAvm2Item::new(None, None, 0)) };
    let next_name = NextNameAvm2Item::new(
        None,
        None,
        alloc_current(make_index()),
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
    );
    assert_eq!(
        render(&boxed(next_name.arena_copy()), &local_data),
        "§§nextname(0, _loc1_)"
    );
    assert!(must_stay_intact2(alloc_current(boxed(
        NextNameAvm2Item::new(
            None,
            None,
            alloc_current(make_index()),
            alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None,))),
        )
    ))));
    assert!(!must_stay_intact1(alloc_current(boxed(
        NextNameAvm2Item::new(
            None,
            None,
            alloc_current(make_index()),
            alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None,))),
        )
    ))));

    let mut local_reg_item = NextValueAvm2Item::new(
        None,
        None,
        alloc_current(make_index()),
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
    );
    local_reg_item.local_reg = Some(alloc_current(boxed(LocalRegAvm2Item::new(
        None, None, 3, None, None,
    ))));
    assert_eq!(
        render(&boxed(local_reg_item.arena_copy()), &local_data),
        "_loc3_"
    );
    assert!(must_stay_intact2(alloc_current(boxed(local_reg_item))));
    let null_item = NullAvm2Item::new(None, None);
    assert!(!must_stay_intact2(alloc_current(boxed(null_item))));

    let same = NextNameAvm2Item::new(
        None,
        None,
        alloc_current(make_index()),
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
    );
    assert!(boxed(next_name.arena_copy()).item_equals(&Rc::new(boxed(same.arena_copy()))));
}

#[test]
fn get_lex_and_descendants_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let used: HashSet<String> = HashSet::new();
    let get_lex = GetLexAvm2Item::new(GetLexAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        multiname_index: 1,
        constants: &constants,
        type_item: None,
        call_type: None,
        is_static: false,
        used_deobfuscations: &used,
    });
    assert_eq!(get_lex.get_raw_property_name(), "com.example.myProp");
    assert_eq!(render(&boxed(get_lex.arena_copy()), &local_data), "myProp");
    let same_lex = GetLexAvm2Item::new(GetLexAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        multiname_index: 1,
        constants: &constants,
        type_item: None,
        call_type: None,
        is_static: false,
        used_deobfuscations: &used,
    });
    assert!(boxed(get_lex.arena_copy()).item_equals(&Rc::new(boxed(same_lex.arena_copy()))));
    let other_lex = GetLexAvm2Item::new(GetLexAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        multiname_index: 2,
        constants: &constants,
        type_item: None,
        call_type: None,
        is_static: false,
        used_deobfuscations: &used,
    });
    assert!(!boxed(get_lex.arena_copy()).item_equals(&Rc::new(boxed(other_lex.arena_copy()))));

    let descendants = GetDescendantsAvm2Item::new(
        None,
        None,
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
        Some(alloc_current(boxed(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        )))),
    );
    assert_eq!(
        render(&boxed(descendants.arena_copy()), &local_data),
        "_loc1_..myProp"
    );
}

#[test]
fn get_property_paths() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let get_property = GetPropertyAvm2Item::new(
        None,
        None,
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
        alloc_current(boxed(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
        None,
        None,
        false,
    );
    assert_eq!(
        render(&boxed(get_property.arena_copy()), &local_data),
        "_loc1_.myProp"
    );
    assert!(!boxed(get_property.arena_copy()).is_compile_time());

    let mut null_cond = GetPropertyAvm2Item::new(
        None,
        None,
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
        alloc_current(boxed(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
        None,
        None,
        false,
    );
    null_cond.null_condition = true;
    assert_eq!(
        render(&boxed(null_cond.arena_copy()), &local_data),
        "_loc1_?.myProp"
    );

    // FindProperty object + matching resolved name gives
    // the NaN/undefined return types (Java returnType).
    let nan_property =
        FullMultinameAvm2Item::new_no_name(true, None, None, 1, Some("NaN".to_string()));
    let nan_item = GetPropertyAvm2Item::new(
        None,
        None,
        alloc_current(boxed(FindPropertyAvm2Item::new(
            None,
            None,
            alloc_current(boxed(FullMultinameAvm2Item::new_no_name(
                true,
                None,
                None,
                1,
                Some("NaN".to_string()),
            ))),
        ))),
        alloc_current(boxed(nan_property)),
        None,
        None,
        false,
    );
    assert!(boxed(nan_item.arena_copy()).is_compile_time());
    let return_type =
        boxed(nan_item.arena_copy()).return_type(alloc_current(boxed(nan_item.arena_copy())));
    let type_item_rc = must_rc(return_type);
    let type_item = type_item_rc
        .as_item::<TypeItem>()
        .expect("Number type item");
    assert_eq!(type_item.full_type_name.to_raw_string(), "Number");
}

#[test]
fn set_and_init_property_paths() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let make_full = || {
        Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))
    };
    let mut set_property = SetPropertyAvm2Item::new(SetPropertyAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        object: alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
        property_name: alloc_current(make_full()),
        value: Some(alloc_current(boxed(IntegerValueAvm2Item::new(
            None, None, 42,
        )))),
        type_item: Some(alloc_current(boxed(TypeItem::unknown()))),
        call_type: None,
        is_static: false,
    });
    assert_eq!(
        render(&boxed(set_property.arena_copy()), &local_data),
        "_loc1_.myProp = 42"
    );
    assert!(boxed(set_property.arena_copy()).has_side_effect());
    // Untyped assignment yields the value's return type.
    let set_return = boxed(set_property.arena_copy())
        .return_type(alloc_current(boxed(set_property.arena_copy())));
    let set_type_rc = must_rc(set_return);
    let set_type = set_type_rc.as_item::<TypeItem>().expect("int type item");
    assert_eq!(set_type.full_type_name.to_raw_string(), "int");
    let get_object = set_property.get_object();
    assert_eq!(render(&must_rc(get_object), &local_data), "_loc1_.myProp");

    // Java appends the operator then "= " itself.
    set_property.compound_operator = Some(BinaryOperator::Add);
    set_property.compound_value = Some(alloc_current(boxed(IntegerValueAvm2Item::new(
        None, None, 3,
    ))));
    assert_eq!(
        render(&boxed(set_property.arena_copy()), &local_data),
        "_loc1_.myProp += 3"
    );

    let init_property = InitPropertyAvm2Item::new(InitPropertyAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        object: alloc_current(boxed(LocalRegAvm2Item::new(None, None, 1, None, None))),
        property_name: alloc_current(make_full()),
        value: Some(alloc_current(boxed(StringAvm2Item::new(
            None,
            None,
            "hi".to_string(),
        )))),
        type_item: None,
        call_type: None,
        is_static: false,
    });
    assert_eq!(
        render(&boxed(init_property.arena_copy()), &local_data),
        "_loc1_.myProp = \"hi\""
    );
    let init_return_rc = must_rc(
        boxed(init_property.arena_copy())
            .return_type(alloc_current(boxed(init_property.arena_copy()))),
    );
    assert!(init_return_rc.as_item::<UnboundedTypeItem>().is_some());
}

#[test]
fn get_slot_records_src_data_local_name() {
    use ffdec_lib::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;

    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let get_slot = GetSlotAvm2Item::new(
        None,
        None,
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 0, None, None))),
        alloc_current(boxed(LocalRegAvm2Item::new(None, None, 0, None, None))),
        4,
        Some(1),
        None,
    );
    assert_eq!(render(&boxed(get_slot.arena_copy()), &local_data), "myProp");
    // Java GetSlotAVM2Item.appendTo (:88):
    // getSrcData().localName = name (6e-101).
    let snapshot = boxed(get_slot.arena_copy())
        .base()
        .src_data_snapshot()
        .expect("src data");
    assert_eq!(snapshot.local_name.as_deref(), Some("myProp"));
}

#[test]
fn get_lex_lexical_branch_records_src_data_local_name() {
    use ash_abc_core::constant_pool::{ConstantPool, Multiname};
    use ash_abc_core::structured::{Abc, Script, Trait};
    use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
    use ffdec_lib::graph::model::local_data::LocalDataParts;

    // Pool: strings 1="pkg" 2="bar"; ns1=(package,pkg),
    // ns2=(namespace,pkg) kind 8; multiname 1 =
    // namespace::bar (lexical target), 2 = pkg::bar
    // (script var trait name).
    let abc_rc = Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![b"".to_vec(), b"pkg".to_vec(), b"bar".to_vec()],
            namespaces: vec![(0, 0), (22, 1), (8, 1)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 2, name: 2 },
                Multiname::QName { ns: 1, name: 2 },
            ],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![Trait {
                name: 2,
                kind: 0,
                slot_or_disp: 1,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        bodies: vec![],
    });
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let indexing = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc_rc));
    let mut local_data = LocalDataParts::new();
    local_data.shared.abc = Some(abc_rc.clone());
    local_data.shared.constants_avm2 = Some(Rc::new(constants.clone()));
    local_data.shared.abc_index = Some(Rc::new(indexing));
    local_data.shared.script_index = 0;
    let used: HashSet<String> = HashSet::new();
    let get_lex = GetLexAvm2Item::new(GetLexAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        multiname_index: 1,
        constants: &constants,
        type_item: None,
        call_type: None,
        is_static: false,
        used_deobfuscations: &used,
    });
    let text = render(&boxed(get_lex.arena_copy()), &local_data);
    assert!(text.contains("bar"), "{text:?}");
    // Java GetLexAVM2Item.appendTo (:99): lexical branch
    // records getSrcData().localName = packageProperty.
    let snapshot = boxed(get_lex.arena_copy())
        .base()
        .src_data_snapshot()
        .expect("src data");
    assert_eq!(snapshot.local_name.as_deref(), Some(text.as_str()));
}
