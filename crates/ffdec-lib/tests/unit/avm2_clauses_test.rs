// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6c-12 tests: clauses package (Declaration/
//! Exception/Filter/ForIn/ForEachIn/Try), SetType and
//! Assignment traits, must_stay_intact1.

use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::model::clauses::assignment_avm2_item::{
    AssignmentAvm2Item, is_assignment_item,
};
use ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::exception_avm2_item::{
    ExceptionAvm2Item, exception_type_name, exception_var_name,
};
use ffdec_lib::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use ffdec_lib::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use ffdec_lib::flash::abc::avm2::model::in_avm2_item::InAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::graph::block::is_block_item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::flash::abc::avm2::model::avm2_item::must_stay_intact1;

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn local_reg(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

#[test]
fn declaration_printing_branches() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    // LocalReg assignment (for..in form).
    let decl = DeclarationAvm2Item::new(local_reg(2), Some(Box::new(TypeItem::int())));
    assert_eq!(render(&decl, &local_data), "var reg2:int");

    let decl_untyped = DeclarationAvm2Item::new_without_type(local_reg(2));
    assert_eq!(render(&decl_untyped, &local_data), "var reg2");

    // SetLocal assignment with value.
    let set_local = SetLocalAvm2Item::new(None, None, 2, Some(int_item(5)), None);
    let decl_set = DeclarationAvm2Item::new(Box::new(set_local), Some(Box::new(TypeItem::int())));
    assert_eq!(render(&decl_set, &local_data), "var reg2:int = 5");

    let set_local2 = SetLocalAvm2Item::new(None, None, 2, Some(int_item(5)), None);
    let mut decl_hidden =
        DeclarationAvm2Item::new(Box::new(set_local2), Some(Box::new(TypeItem::int())));
    decl_hidden.show_value = false;
    assert_eq!(render(&decl_hidden, &local_data), "var reg2:int");

    // Generic fallback branch.
    let decl_generic = DeclarationAvm2Item::new(int_item(5), Some(Box::new(TypeItem::int())));
    assert_eq!(render(&decl_generic, &local_data), "var 5:int");
    assert!(!decl_generic.has_return_value());
}

#[test]
fn exception_names_and_intact() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let exception = abc::structured::Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 3,
        variable_name: 5,
    };
    assert_eq!(exception_var_name(&exception, &local_data), "bar");
    assert_eq!(exception_type_name(&exception, &local_data), "Foo");

    let default_exception = abc::structured::Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 0,
        variable_name: 0,
    };
    assert_eq!(
        exception_var_name(&default_exception, &local_data),
        "_loc_e_"
    );
    assert_eq!(exception_type_name(&default_exception, &local_data), "*");

    let item = ExceptionAvm2Item::new(exception.clone());
    assert_eq!(render(&item, &local_data), "bar");
    assert!(must_stay_intact1(&item));
    let plain = IntegerValueAvm2Item::new(None, None, 1);
    assert!(!must_stay_intact1(&plain));
}

#[test]
fn filter_and_for_in_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let filter = FilterAvm2Item::new(None, None, int_item(1), int_item(2));
    assert_eq!(render(&filter, &local_data), "1.(2)");

    let expression = || Box::new(InAvm2Item::new(None, None, int_item(1), int_item(2)));

    let for_in = ForInAvm2Item::new(
        None,
        None,
        Loop::new(1, None, None),
        expression(),
        Some(vec![int_item(3)]),
    );
    let text = render(&for_in, &local_data);
    assert!(text.starts_with("for(1 in 2)"), "got: {text}");
    assert!(is_block_item(&for_in));
    assert!(!for_in.needs_semicolon());

    let for_each = ForEachInAvm2Item::new(
        None,
        None,
        Loop::new(2, None, None),
        expression(),
        Some(vec![int_item(3)]),
    );
    let text = render(&for_each, &local_data);
    assert!(text.starts_with("for each(1 in 2)"), "got: {text}");
    assert!(is_block_item(&for_each));
}

#[test]
fn try_item_printing_and_block() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let exception = abc::structured::Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 3,
        variable_name: 5,
    };
    let try_item = TryAvm2Item::new(
        Some(vec![int_item(1)]),
        vec![exception.clone()],
        vec![vec![int_item(2)]],
        None,
        String::new(),
    );
    let text = render(&try_item, &local_data);
    assert!(text.contains("try"), "got: {text}");
    assert!(text.contains("catch(bar:Foo)"), "got: {text}");
    assert!(!text.contains("finally"), "got: {text}");
    assert!(is_block_item(&try_item));

    let try_finally = TryAvm2Item::new(
        Some(vec![int_item(1)]),
        Vec::new(),
        Vec::new(),
        Some(vec![int_item(3)]),
        String::new(),
    );
    let text = render(&try_finally, &local_data);
    assert!(text.contains("finally"), "got: {text}");
}

#[test]
fn set_type_and_assignment_traits() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let mut set_local = SetLocalAvm2Item::new(None, None, 2, Some(int_item(5)), None);
    let declaration = DeclarationAvm2Item::new(local_reg(2), Some(Box::new(TypeItem::int())));
    set_local.set_declaration(Some(Box::new(declaration)));
    assert!(set_local.get_declaration().is_some());
    assert!(ffdec_lib::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(&set_local));
    assert!(is_assignment_item(&set_local));

    let object = AssignmentAvm2Item::get_object(&set_local);
    assert_eq!(render(object.as_ref(), &local_data), "reg2");

    let post_inc = PostIncrementAvm2Item::new(None, None, local_reg(1), None);
    assert!(is_assignment_item(&post_inc));
    assert!(!ffdec_lib::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(&post_inc));
    let object = AssignmentAvm2Item::get_object(&post_inc);
    assert_eq!(render(object.as_ref(), &local_data), "reg1");
}
