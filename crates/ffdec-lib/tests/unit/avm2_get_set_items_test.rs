// SPDX-License-Identifier: LGPL-3.0-or-later
//! `NextName`/`NextValue`,
//! `GetLex`, `GetDescendants`, `GetProperty`,
//! `SetProperty`, `InitProperty` items.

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
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::unbounded_type_item::UnboundedTypeItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

#[test]
fn next_name_value_printing_and_intact() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let make_index =
        || -> Box<dyn GraphTargetItem> { Box::new(IntegerValueAvm2Item::new(None, None, 0)) };
    let next_name = NextNameAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(make_index()),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
    );
    assert_eq!(render(&next_name, &local_data), "§§nextname(0,_loc1_)");
    assert!(must_stay_intact2(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(NextNameAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(make_index()),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
                None, None, 1, None, None,
            ))),
        )))
    ));
    assert!(!must_stay_intact1(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(NextNameAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(make_index()),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
                None, None, 1, None, None,
            ))),
        )))
    ));

    let mut local_reg_item = NextValueAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(make_index()),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
    );
    local_reg_item.local_reg = Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        LocalRegAvm2Item::new(None, None, 3, None, None),
    )));
    assert_eq!(render(&local_reg_item, &local_data), "_loc3_");
    assert!(must_stay_intact2(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(local_reg_item))
    ));
    let null_item = NullAvm2Item::new(None, None);
    assert!(!must_stay_intact2(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(null_item))
    ));

    let same = NextNameAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(make_index()),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
    );
    assert!(next_name.item_equals(&std::rc::Rc::new(
        Box::new(same.arena_copy()) as Box<dyn GraphTargetItem>
    )));
}

#[test]
fn get_lex_and_descendants_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let used: HashSet<String> = HashSet::new();
    let get_lex = GetLexAvm2Item::new(None, None, 1, &constants, None, None, false, &used);
    assert_eq!(get_lex.get_raw_property_name(), "com.example.myProp");
    assert_eq!(render(&get_lex, &local_data), "myProp");
    let same_lex = GetLexAvm2Item::new(None, None, 1, &constants, None, None, false, &used);
    assert!(get_lex.item_equals(&std::rc::Rc::new(
        Box::new(same_lex.arena_copy()) as Box<dyn GraphTargetItem>
    )));
    let other_lex = GetLexAvm2Item::new(None, None, 2, &constants, None, None, false, &used);
    assert!(!get_lex.item_equals(&std::rc::Rc::new(
        Box::new(other_lex.arena_copy()) as Box<dyn GraphTargetItem>
    )));

    let descendants = GetDescendantsAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            FullMultinameAvm2Item::new_no_name(true, None, None, 1, None),
        ))),
    );
    assert_eq!(render(&descendants, &local_data), "_loc1_..myProp");
}

#[test]
fn get_property_paths() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let get_property = GetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
        None,
        None,
        false,
    );
    assert_eq!(render(&get_property, &local_data), "_loc1_.myProp");
    assert!(!get_property.is_compile_time());

    let mut null_cond = GetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        ))),
        None,
        None,
        false,
    );
    null_cond.null_condition = true;
    assert_eq!(render(&null_cond, &local_data), "_loc1_?.myProp");

    // FindProperty object + matching resolved name gives
    // the NaN/undefined return types (Java returnType).
    let nan_property =
        FullMultinameAvm2Item::new_no_name(true, None, None, 1, Some("NaN".to_string()));
    let nan_item = GetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(FindPropertyAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(Box::new(
                FullMultinameAvm2Item::new_no_name(true, None, None, 1, Some("NaN".to_string())),
            )),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(nan_property)),
        None,
        None,
        false,
    );
    assert!(nan_item.is_compile_time());
    let return_type = nan_item.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        nan_item.arena_copy(),
    )));
    let type_item_rc = ffdec_lib::graph::unit_arena::must_rc(return_type);
    let type_item = type_item_rc
        .as_any()
        .downcast_ref::<TypeItem>()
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
    let mut set_property = SetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(make_full()),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 42),
        ))),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::unknown(),
        ))),
        None,
        false,
    );
    assert_eq!(render(&set_property, &local_data), "_loc1_.myProp = 42");
    assert!(set_property.has_side_effect());
    // Untyped assignment yields the value's return type.
    let set_return = set_property.return_type(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(set_property.arena_copy()),
    ));
    let set_type_rc = ffdec_lib::graph::unit_arena::must_rc(set_return);
    let set_type = set_type_rc
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("int type item");
    assert_eq!(set_type.full_type_name.to_raw_string(), "int");
    let get_object = set_property.get_object();
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(get_object),
            &local_data
        ),
        "_loc1_.myProp"
    );

    // Java appends the operator then "= " itself.
    set_property.compound_operator = Some("+".to_string());
    set_property.compound_value = Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        IntegerValueAvm2Item::new(None, None, 3),
    )));
    assert_eq!(render(&set_property, &local_data), "_loc1_.myProp += 3");

    let init_property = InitPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(make_full()),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            StringAvm2Item::new(None, None, "hi".to_string()),
        ))),
        None,
        None,
        false,
    );
    assert_eq!(
        render(&init_property, &local_data),
        "_loc1_.myProp = \"hi\""
    );
    let init_return_rc = ffdec_lib::graph::unit_arena::must_rc(init_property.return_type(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(init_property.arena_copy())),
    ));
    assert!(
        init_return_rc
            .as_any()
            .downcast_ref::<UnboundedTypeItem>()
            .is_some()
    );
}

#[test]
fn get_slot_records_src_data_local_name() {
    use ffdec_lib::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;

    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let get_slot = GetSlotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 0, None, None,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 0, None, None,
        ))),
        4,
        Some(1),
        None,
    );
    assert_eq!(render(&get_slot, &local_data), "myProp");
    // Java GetSlotAVM2Item.appendTo (:88):
    // getSrcData().localName = name (6e-101).
    let snapshot = get_slot.base().src_data_snapshot().expect("src data");
    assert_eq!(snapshot.local_name.as_deref(), Some("myProp"));
}

#[test]
fn get_lex_lexical_branch_records_src_data_local_name() {
    use ash_abc_core::constant_pool::{ConstantPool, Multiname};
    use ash_abc_core::structured::{Abc, Script, Trait};
    use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
    use ffdec_lib::graph::model::local_data::LocalData;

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
    let mut local_data = LocalData::new();
    local_data.abc = Some(abc_rc.clone());
    local_data.constants_avm2 = Some(Rc::new(constants.clone()));
    local_data.abc_index = Some(Rc::new(indexing));
    local_data.script_index = 0;
    let used: HashSet<String> = HashSet::new();
    let get_lex = GetLexAvm2Item::new(None, None, 1, &constants, None, None, false, &used);
    let text = render(&get_lex, &local_data);
    assert!(text.contains("bar"), "{text:?}");
    // Java GetLexAVM2Item.appendTo (:99): lexical branch
    // records getSrcData().localName = packageProperty.
    let snapshot = get_lex.base().src_data_snapshot().expect("src data");
    assert_eq!(snapshot.local_name.as_deref(), Some(text.as_str()));
}
