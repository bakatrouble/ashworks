// SPDX-License-Identifier: LGPL-3.0-or-later
//! Increment/decrement family
//! (`Increment`, `Decrement`, `PostIncrement`,
//! `PostDecrement`, `IncLocal`, `DecLocal`).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use ffdec_lib::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use ffdec_lib::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn increment_decrement_printing_and_results() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let increment = IncrementAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
    );
    assert_eq!(render(&increment, &local_data), "5 + 1");
    assert_eq!(increment.get_result(), Some(EcmaValue::Number(6.0)));
    assert!(increment.is_compile_time());

    let decrement = DecrementAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            LocalRegAvm2Item::new(None, None, 1, None, None),
        ))),
    );
    assert_eq!(render(&decrement, &local_data), "_loc1_ - 1");

    let float_increment = IncrementAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
    );
    let float_type = float_increment.return_type(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(float_increment.arena_copy()),
    ));
    let float_type_item_rc = ffdec_lib::graph::unit_arena::must_rc(float_type);
    let float_type_item = float_type_item_rc
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("number type item");
    assert_eq!(float_type_item.full_type_name.to_raw_string(), "Number");
}

#[test]
fn post_and_local_inc_dec_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let post_increment = PostIncrementAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 2, None, None,
        ))),
        None,
    );
    assert_eq!(render(&post_increment, &local_data), "_loc2_++");
    assert!(post_increment.has_side_effect());

    let post_decrement = PostDecrementAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 2, None, None,
        ))),
        None,
    );
    assert_eq!(render(&post_decrement, &local_data), "_loc2_--");

    let inc_local = IncLocalAvm2Item::new(None, None, 3, None);
    assert_eq!(render(&inc_local, &local_data), "_loc3_++");
    assert!(!inc_local.has_return_value());

    let dec_local = DecLocalAvm2Item::new(None, None, 3, None);
    assert_eq!(render(&dec_local, &local_data), "_loc3_--");
    assert!(
        inc_local.item_equals(&std::rc::Rc::new(
            Box::new(IncLocalAvm2Item::new(None, None, 3, None)) as Box<dyn GraphTargetItem>
        ))
    );
    assert!(!inc_local.item_equals(&std::rc::Rc::new(
        Box::new(dec_local.arena_copy()) as Box<dyn GraphTargetItem>
    )));
}
