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
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::unit_arena::must_rc;

fn int_item(value: i32) -> GraphItem {
    GraphItem::from(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn increment_decrement_printing_and_results() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let increment = IncrementAvm2Item::new(None, None, Some(alloc_current(int_item(5))));
    assert_eq!(
        render(&GraphItem::from(increment.arena_copy()), &local_data),
        "5 + 1"
    );
    assert_eq!(
        GraphItem::from(increment.arena_copy()).get_result(),
        Some(EcmaValue::Number(6.0))
    );
    assert!(GraphItem::from(increment.arena_copy()).is_compile_time());

    let decrement = DecrementAvm2Item::new(
        None,
        None,
        Some(alloc_current(Box::new(LocalRegAvm2Item::new(
            None, None, 1, None, None,
        )))),
    );
    assert_eq!(
        render(&GraphItem::from(decrement.arena_copy()), &local_data),
        "_loc1_ - 1"
    );

    let float_increment = IncrementAvm2Item::new(None, None, Some(alloc_current(int_item(5))));
    let float_type = GraphItem::from(float_increment.arena_copy())
        .return_type(alloc_current(Box::new(float_increment.arena_copy())));
    let float_type_item_rc = must_rc(float_type);
    let float_type_item = float_type_item_rc
        .as_item::<TypeItem>()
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
        alloc_current(Box::new(LocalRegAvm2Item::new(None, None, 2, None, None))),
        None,
    );
    assert_eq!(
        render(&GraphItem::from(post_increment.arena_copy()), &local_data),
        "_loc2_++"
    );
    assert!(GraphItem::from(post_increment.arena_copy()).has_side_effect());

    let post_decrement = PostDecrementAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(LocalRegAvm2Item::new(None, None, 2, None, None))),
        None,
    );
    assert_eq!(
        render(&GraphItem::from(post_decrement.arena_copy()), &local_data),
        "_loc2_--"
    );

    let inc_local = IncLocalAvm2Item::new(None, None, 3, None);
    assert_eq!(
        render(&GraphItem::from(inc_local.arena_copy()), &local_data),
        "_loc3_++"
    );
    assert!(!GraphItem::from(inc_local.arena_copy()).has_return_value());

    let dec_local = DecLocalAvm2Item::new(None, None, 3, None);
    assert_eq!(
        render(&GraphItem::from(dec_local.arena_copy()), &local_data),
        "_loc3_--"
    );
    assert!(
        GraphItem::from(inc_local.arena_copy()).item_equals(&Rc::new(GraphItem::from(
            IncLocalAvm2Item::new(None, None, 3, None)
        )))
    );
    assert!(
        !GraphItem::from(inc_local.arena_copy())
            .item_equals(&Rc::new(GraphItem::from(dec_local.arena_copy())))
    );
}
