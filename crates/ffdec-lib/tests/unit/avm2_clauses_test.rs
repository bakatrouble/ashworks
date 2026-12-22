// SPDX-License-Identifier: LGPL-3.0-or-later
//! Clauses package (Declaration/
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
use ffdec_lib::graph::item_arena::alloc_current;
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
    let decl = DeclarationAvm2Item::new(
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    assert_eq!(render(&decl, &local_data), "var _loc2_:int");

    let decl_untyped = DeclarationAvm2Item::new_without_type(
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
    );
    assert_eq!(render(&decl_untyped, &local_data), "var _loc2_");

    // SetLocal assignment with value.
    let set_local = SetLocalAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
        None,
    );
    let decl_set = DeclarationAvm2Item::new(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(set_local)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    assert_eq!(render(&decl_set, &local_data), "var _loc2_:int = 5");

    let set_local2 = SetLocalAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
        None,
    );
    let mut decl_hidden = DeclarationAvm2Item::new(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(set_local2)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    decl_hidden.show_value = false;
    assert_eq!(render(&decl_hidden, &local_data), "var _loc2_:int");

    // Generic fallback branch.
    let decl_generic = DeclarationAvm2Item::new(
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    assert_eq!(render(&decl_generic, &local_data), "var 5:int");
    assert!(!decl_generic.has_return_value());
}

#[test]
fn exception_names_and_intact() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let exception = ash_abc_core::structured::Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 3,
        variable_name: 5,
    };
    assert_eq!(exception_var_name(&exception, &local_data), "bar");
    assert_eq!(exception_type_name(&exception, &local_data), "Foo");

    let default_exception = ash_abc_core::structured::Exception {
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
    assert!(must_stay_intact1(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(item))
    ));
    let plain = IntegerValueAvm2Item::new(None, None, 1);
    assert!(!must_stay_intact1(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(plain))
    ));
}

fn ensure_unit() {
    if ffdec_lib::graph::item_arena::current_arena().is_none() {
        let (_arena, guard) = ffdec_lib::graph::item_arena::open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: Box<dyn GraphTargetItem>) -> ffdec_lib::graph::item_arena::ItemId {
    ensure_unit();
    ffdec_lib::graph::item_arena::id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ffdec_lib::graph::item_arena::ItemId> {
    ensure_unit();
    ffdec_lib::graph::item_arena::ids_from_boxes(boxes)
}

#[test]
fn filter_and_for_in_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let filter = FilterAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(render(&filter, &local_data), "1.(2)");

    let expression = || {
        Box::new(InAvm2Item::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ))
    };

    let for_in = ForInAvm2Item::new(
        None,
        None,
        Loop::new(1, None, None),
        expression(),
        Some(ids(vec![int_item(3)])),
    );
    let text = render(&for_in, &local_data);
    assert!(text.starts_with("for(1 in 2)"), "got: {text}");
    assert!(is_block_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(for_in.arena_copy())
    )));
    assert!(!for_in.needs_semicolon());

    let for_each = ForEachInAvm2Item::new(
        None,
        None,
        Loop::new(2, None, None),
        expression(),
        Some(ids(vec![int_item(3)])),
    );
    let text = render(&for_each, &local_data);
    assert!(text.starts_with("for each(1 in 2)"), "got: {text}");
    assert!(is_block_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(for_each.arena_copy())
    )));
}

#[test]
fn try_item_printing_and_block() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let exception = ash_abc_core::structured::Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 3,
        variable_name: 5,
    };
    let try_item = TryAvm2Item::new(
        Some(ids(vec![int_item(1)])),
        vec![exception.clone()],
        vec![ids(vec![int_item(2)])],
        None,
        String::new(),
    );
    let text = render(&try_item, &local_data);
    assert!(text.contains("try"), "got: {text}");
    assert!(text.contains("catch(bar:Foo)"), "got: {text}");
    assert!(!text.contains("finally"), "got: {text}");
    assert!(is_block_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(try_item.arena_copy())
    )));

    let try_finally = TryAvm2Item::new(
        Some(ids(vec![int_item(1)])),
        Vec::new(),
        Vec::new(),
        Some(ids(vec![int_item(3)])),
        String::new(),
    );
    let text = render(&try_finally, &local_data);
    assert!(text.contains("finally"), "got: {text}");
}

#[test]
fn set_type_and_assignment_traits() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let mut set_local = SetLocalAvm2Item::new(
        None,
        None,
        2,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
        None,
    );
    let declaration = DeclarationAvm2Item::new(
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    set_local.set_declaration(Some(Box::new(declaration)));
    assert!(set_local.get_declaration().is_some());
    let set_id = alloc_current(Box::new(set_local.arena_copy()));
    assert!(ffdec_lib::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(set_id));
    assert!(is_assignment_item(set_id));

    let object = AssignmentAvm2Item::get_object(&set_local);
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(object),
            &local_data
        ),
        "_loc2_"
    );

    let post_inc = PostIncrementAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        None,
    );
    let post_id = alloc_current(Box::new(post_inc.arena_copy()));
    assert!(is_assignment_item(post_id));
    assert!(!ffdec_lib::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(post_id));
    let object = AssignmentAvm2Item::get_object(&post_inc);
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(object),
            &local_data
        ),
        "_loc1_"
    );
}

#[test]
fn handle_declare_reg_minreg_numeric_default_and_undefined() {
    use ffdec_lib::flash::abc::avm2::avm2_code::inject_declare_ir::{
        DeclAssign, DeclaredRegisters, handle_declare_reg_ir,
    };
    use ffdec_lib::ir::{Expr, ExprKind, Lit};
    use std::rc::Rc;

    let int_zero = || Expr::new(ExprKind::Lit(Lit::Int(0, Rc::from("0"), false)));
    let set_local = |value: ffdec_lib::ir::ExprRef| DeclAssign::AssignLocalStmt {
        reg: 3,
        value: Some(value),
        compound_op: None,
        compound_value: None,
        ty: None,
        hide_value: false,
    };

    // Reserved register (reg < minreg): unchanged.
    let mut declared: DeclaredRegisters = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let (wrapped, declared_now) =
        handle_declare_reg_ir(4, &set_local(int_zero()), &mut declared, 3);
    assert!(
        !declared_now && wrapped.is_none(),
        "reserved register stays plain"
    );
    assert!(declared.is_empty());

    // First declaration with a 0 initializer: numeric
    // default flag on the stored declaration.
    let (wrapped, declared_now) =
        handle_declare_reg_ir(1, &set_local(int_zero()), &mut declared, 3);
    assert!(
        declared_now && wrapped.is_some(),
        "first assignment declares"
    );
    let master = declared.get(&3).expect("declared");
    assert!(master.is_numeric_default);

    // A later coerced assignment to int retypes the
    // declaration and clears the numeric-default flag.
    let coerced = Expr::new(ExprKind::Coerce {
        value: int_zero(),
        ty: ffdec_lib::ir::TypeExpr::new("int"),
        display_downcast: false,
    });
    let (_wrapped, declared_now) = handle_declare_reg_ir(1, &set_local(coerced), &mut declared, 3);
    assert!(!declared_now, "later assignment is not re-declared");
    let master = declared.get(&3).expect("declared");
    assert!(!master.is_numeric_default);
    assert_eq!(
        master.ty.as_ref().map(ffdec_lib::ir::TypeExpr::as_str),
        Some("int"),
        "declaration retyped to int"
    );

    // Undefined initializer: type-is-undefined flag.
    let mut declared2: DeclaredRegisters = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let undefined = Expr::new(ExprKind::Lit(Lit::Undefined));
    let _ = handle_declare_reg_ir(1, &set_local(undefined), &mut declared2, 2);
    assert!(declared2.get(&2).expect("declared").is_undefined);
}

#[test]
fn move_super_out_of_early_return_moves_rest_into_negated_if() {
    use ffdec_lib::flash::abc::avm2::avm2_code::to_graph_ir_tail::move_super_out_of_early_return_ir;
    use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};
    use std::rc::Rc;

    let mut list: Vec<Stmt> = vec![
        Stmt::If {
            cond: Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false))),
            then_: vec![Stmt::Return(None)],
            els: Vec::new(),
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        },
        Stmt::Expr(Expr::new(ExprKind::SuperConstruct {
            prefix: None,
            args: Vec::new(),
        })),
    ];
    move_super_out_of_early_return_ir(&mut list);

    assert_eq!(list.len(), 1, "early-return if absorbs the rest");
    let Stmt::If { then_, els, .. } = &list[0] else {
        panic!("if statement expected");
    };
    assert_eq!(then_.len(), 1);
    assert!(
        matches!(
            &then_[0],
            Stmt::Expr(e) if matches!(e.kind, ExprKind::SuperConstruct { .. })
        ),
        "super() moved into the negated branch"
    );
    assert!(els.is_empty());
}
