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
    assert_eq!(render(&decl, &local_data), "var _loc2_:int");

    let decl_untyped = DeclarationAvm2Item::new_without_type(local_reg(2));
    assert_eq!(render(&decl_untyped, &local_data), "var _loc2_");

    // SetLocal assignment with value.
    let set_local = SetLocalAvm2Item::new(None, None, 2, Some(int_item(5)), None);
    let decl_set = DeclarationAvm2Item::new(Box::new(set_local), Some(Box::new(TypeItem::int())));
    assert_eq!(render(&decl_set, &local_data), "var _loc2_:int = 5");

    let set_local2 = SetLocalAvm2Item::new(None, None, 2, Some(int_item(5)), None);
    let mut decl_hidden =
        DeclarationAvm2Item::new(Box::new(set_local2), Some(Box::new(TypeItem::int())));
    decl_hidden.show_value = false;
    assert_eq!(render(&decl_hidden, &local_data), "var _loc2_:int");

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
    assert_eq!(render(object.as_ref(), &local_data), "_loc2_");

    let post_inc = PostIncrementAvm2Item::new(None, None, local_reg(1), None);
    assert!(is_assignment_item(&post_inc));
    assert!(!ffdec_lib::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(&post_inc));
    let object = AssignmentAvm2Item::get_object(&post_inc);
    assert_eq!(render(object.as_ref(), &local_data), "_loc1_");
}

#[test]
fn handle_declare_reg_minreg_numeric_default_and_undefined() {
    use ffdec_lib::flash::abc::avm2::avm2_code::declarations::handle_declare_reg;
    use ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::type_item::TypeItem;

    let set_local = |value: Box<dyn GraphTargetItem>| {
        Box::new(SetLocalAvm2Item::new(None, None, 3, Some(value), None))
            as Box<dyn GraphTargetItem>
    };

    // Reserved register (reg < minreg): returned unchanged.
    let mut declared: Vec<Option<Box<DeclarationAvm2Item>>> = Vec::new();
    let unchanged = handle_declare_reg(
        4,
        set_local(Box::new(IntegerValueAvm2Item::new(None, None, 0))),
        &mut declared,
        3,
    );
    assert!(
        unchanged
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()
            .is_some(),
        "reserved register stays a plain setlocal"
    );
    assert!(declared.is_empty());

    // First declaration with a 0 initializer: numeric
    // default flag on the stored declaration.
    let first = handle_declare_reg(
        1,
        set_local(Box::new(IntegerValueAvm2Item::new(None, None, 0))),
        &mut declared,
        3,
    );
    assert!(
        first
            .as_any()
            .downcast_ref::<DeclarationAvm2Item>()
            .is_some(),
        "first assignment declares"
    );
    let master = declared[3].as_ref().expect("declared");
    assert!(master.type_is_numeric_default);

    // A later coerced assignment to int retypes the
    // declaration and clears the numeric-default flag.
    let coerced = ConvertAvm2Item::new(
        None,
        None,
        Box::new(IntegerValueAvm2Item::new(None, None, 7)),
        Box::new(TypeItem::int()),
    );
    let second = handle_declare_reg(1, set_local(Box::new(coerced)), &mut declared, 3);
    assert!(
        second.as_any().downcast_ref::<SetLocalAvm2Item>().is_some(),
        "later assignment is not re-wrapped"
    );
    let master = declared[3].as_ref().expect("declared");
    assert!(!master.type_is_numeric_default);
    let retyped = master
        .type_item
        .as_ref()
        .expect("type present")
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("type item");
    assert!(retyped.type_eq(&TypeItem::int()));

    // Undefined initializer: type-is-undefined flag.
    let mut declared2: Vec<Option<Box<DeclarationAvm2Item>>> = Vec::new();
    let _ = handle_declare_reg(
        1,
        set_local(Box::new(UndefinedAvm2Item::new(None, None))),
        &mut declared2,
        2,
    );
    assert!(declared2[2].as_ref().expect("declared").type_is_undefined);
}

#[test]
fn move_super_out_of_early_return_moves_rest_into_negated_if() {
    use ffdec_lib::flash::abc::avm2::avm2_code::inject_declarations::move_super_out_of_early_return;
    use ffdec_lib::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::if_item::IfItem;

    let early_return_if = IfItem::new(
        None,
        None,
        None,
        Box::new(IntegerValueAvm2Item::new(None, None, 1)),
        vec![Box::new(ReturnVoidAvm2Item::new(None, None))],
        Vec::new(),
    );
    let construct_super = ConstructSuperAvm2Item::new(
        None,
        None,
        Box::new(ThisAvm2Item::new(None, None, None, false, false)),
        Vec::new(),
    );
    let mut list: Vec<Box<dyn GraphTargetItem>> =
        vec![Box::new(early_return_if), Box::new(construct_super)];
    move_super_out_of_early_return(&mut list);

    assert_eq!(list.len(), 1, "early-return if absorbs the rest");
    let moved = list[0].as_any().downcast_ref::<IfItem>().expect("if item");
    assert_eq!(moved.on_true.len(), 1);
    assert!(
        moved.on_true[0]
            .as_any()
            .downcast_ref::<ConstructSuperAvm2Item>()
            .is_some(),
        "super() moved into the negated branch"
    );
    assert!(moved.on_false.is_empty());
}
