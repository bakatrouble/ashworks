// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6c-3 tests: `NextName`/`NextValue`,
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
        make_index(),
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
    );
    assert_eq!(render(&next_name, &local_data), "§§nextname(0,_loc1_)");
    assert!(must_stay_intact2(&next_name));
    assert!(!must_stay_intact1(&next_name));

    let mut local_reg_item = NextValueAvm2Item::new(
        None,
        None,
        make_index(),
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
    );
    local_reg_item.local_reg = Some(Box::new(LocalRegAvm2Item::new(None, None, 3, None, None)));
    assert_eq!(render(&local_reg_item, &local_data), "_loc3_");
    assert!(must_stay_intact2(&local_reg_item));
    let null_item = NullAvm2Item::new(None, None);
    assert!(!must_stay_intact2(&null_item));

    let same = NextNameAvm2Item::new(
        None,
        None,
        make_index(),
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
    );
    assert!(next_name.item_equals(&same));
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
    assert!(get_lex.item_equals(&same_lex));
    let other_lex = GetLexAvm2Item::new(None, None, 2, &constants, None, None, false, &used);
    assert!(!get_lex.item_equals(&other_lex));

    let descendants = GetDescendantsAvm2Item::new(
        None,
        None,
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
        Some(Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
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
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
        Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        )),
        None,
        None,
        false,
    );
    assert_eq!(render(&get_property, &local_data), "_loc1_.myProp");
    assert!(!get_property.is_compile_time());

    let mut null_cond = GetPropertyAvm2Item::new(
        None,
        None,
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
        Box::new(FullMultinameAvm2Item::new_no_name(
            true, None, None, 1, None,
        )),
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
        Box::new(FindPropertyAvm2Item::new(
            None,
            None,
            Box::new(FullMultinameAvm2Item::new_no_name(
                true,
                None,
                None,
                1,
                Some("NaN".to_string()),
            )),
        )),
        Box::new(nan_property),
        None,
        None,
        false,
    );
    assert!(nan_item.is_compile_time());
    let return_type = nan_item.return_type();
    let type_item = return_type
        .as_ref()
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
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
        make_full(),
        Some(Box::new(IntegerValueAvm2Item::new(None, None, 42))),
        Some(Box::new(TypeItem::unknown())),
        None,
        false,
    );
    assert_eq!(render(&set_property, &local_data), "_loc1_.myProp = 42");
    assert!(set_property.has_side_effect());
    // Untyped assignment yields the value's return type.
    let set_return = set_property.return_type();
    let set_type = set_return
        .as_ref()
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("int type item");
    assert_eq!(set_type.full_type_name.to_raw_string(), "int");
    let get_object = set_property.get_object();
    assert_eq!(render(get_object.as_ref(), &local_data), "_loc1_.myProp");

    // Java appends the operator then "= " itself.
    set_property.compound_operator = Some("+".to_string());
    set_property.compound_value = Some(Box::new(IntegerValueAvm2Item::new(None, None, 3)));
    assert_eq!(render(&set_property, &local_data), "_loc1_.myProp += 3");

    let init_property = InitPropertyAvm2Item::new(
        None,
        None,
        Box::new(LocalRegAvm2Item::new(None, None, 1, None, None)),
        make_full(),
        Some(Box::new(StringAvm2Item::new(None, None, "hi".to_string()))),
        None,
        None,
        false,
    );
    assert_eq!(
        render(&init_property, &local_data),
        "_loc1_.myProp = \"hi\""
    );
    let init_return = init_property.return_type();
    assert!(
        init_return
            .as_ref()
            .as_any()
            .downcast_ref::<UnboundedTypeItem>()
            .is_some()
    );
}
