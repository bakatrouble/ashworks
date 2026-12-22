// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call family
//! (`CallProperty`/`CallMethod`/`CallStatic`/`CallSuper`),
//! super family (`GetSuper`/`SetSuper`), slot family
//! (`GetSlot`/`SetSlot`).

use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn full_name() -> Box<FullMultinameAvm2Item> {
    Box::new(FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None,
    ))
}

fn local_reg(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

#[test]
fn call_property_and_method_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let call_property = CallPropertyAvm2Item::new(
        None,
        None,
        false,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
                None, None, 1,
            )) as Box<dyn GraphTargetItem>),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                None,
                None,
                "x".to_string(),
            ))),
        ],
        None,
        false,
    );
    assert_eq!(
        render(&call_property, &local_data),
        "_loc1_.myProp(1,\"x\")"
    );
    assert!(call_property.has_side_effect());

    let call_method = CallMethodAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        "foo".to_string(),
        vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 3),
        ))],
    );
    assert_eq!(render(&call_method, &local_data), "_loc2_.foo(3)");

    let int_receiver = CallStaticAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
            None, None, 5,
        ))),
        "foo".to_string(),
        vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 3),
        ))],
    );
    assert_eq!(render(&int_receiver, &local_data), "(5).foo(3)");
}

#[test]
fn super_family_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let this_item = || -> Box<dyn GraphTargetItem> {
        Box::new(ThisAvm2Item::new(None, None, None, false, false))
    };

    let call_super = CallSuperAvm2Item::new(
        None,
        None,
        true,
        ffdec_lib::graph::item_arena::alloc_current(this_item()),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 1),
        ))],
    );
    assert_eq!(render(&call_super, &local_data), "super.myProp(1)");
    assert!(!call_super.has_return_value());

    let call_super_reg = CallSuperAvm2Item::new(
        None,
        None,
        true,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        Vec::new(),
    );
    assert_eq!(
        render(&call_super_reg, &local_data),
        "_loc1_.super.myProp()"
    );

    let get_super = GetSuperAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(this_item()),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        None,
        None,
        false,
    );
    assert_eq!(render(&get_super, &local_data), "super.myProp");

    let set_super = SetSuperAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 9),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(this_item()),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        None,
        None,
        false,
    );
    assert_eq!(render(&set_super, &local_data), "super.myProp = 9");
    let set_return = set_super.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        set_super.arena_copy(),
    )));
    let set_type_rc = ffdec_lib::graph::unit_arena::must_rc(set_return);
    let set_type = set_type_rc
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("int type item");
    assert_eq!(set_type.full_type_name.to_raw_string(), "int");
}

#[test]
fn slot_family_printing() {
    let abc_rc = Rc::new(make_abc());
    let mut local_data = make_local_data(&abc_rc);

    let unnamed = GetSlotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        4,
        None,
        None,
    );
    assert_eq!(render(&unnamed, &local_data), "_loc2_.§§slot[4]");

    let named = GetSlotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        4,
        Some(1),
        None,
    );
    assert_eq!(render(&named, &local_data), "myProp");
    assert_eq!(named.get_name_as_str(&local_data), "myProp");

    let set_slot = SetSlotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        4,
        Some(1),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            IntegerValueAvm2Item::new(None, None, 9),
        ))),
        None,
    );
    assert_eq!(render(&set_slot, &local_data), "myProp = 9");
    let get_object = set_slot.get_object();
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(get_object),
            &local_data
        ),
        "myProp"
    );

    // Activation-parameter self-assignment prints nothing.
    local_data.local_reg_names.insert(5, "myProp".to_string());
    let self_assign = SetSlotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        4,
        Some(1),
        Some(ffdec_lib::graph::item_arena::alloc_current(local_reg(5))),
        None,
    );
    assert_eq!(render(&self_assign, &local_data), "");
}
