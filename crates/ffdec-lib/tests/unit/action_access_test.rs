// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 access-family model items
//! (get/set variable/member/property, store register,
//! class member scope).

use ash_ast::as2::ast::BinaryOperator;
use std::collections::HashSet;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    As2ClassMemberScope, GetMemberActionItem, GetPropertyActionItem, GetVariableActionItem,
    SetMemberActionItem, SetPropertyActionItem, SetTypeActionItem, SetVariableActionItem,
    StoreRegisterActionItem, is_set_type_action_item,
};
use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::clone_id;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::unit_arena::must_rc;

fn render(item: &GraphItem) -> String {
    render_with(item, &SharedContext::new(), &RenderState::new())
}

fn render_with(item: &GraphItem, shared: &SharedContext, state: &RenderState) -> String {
    let writer = item.tokens(shared, state).render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Int(
        number,
    ))))
}

fn str_value(text: &str) -> ItemId {
    alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
        text.to_string(),
    ))))
}

fn variable(name: &str) -> ItemId {
    alloc_current(Box::new(GetVariableActionItem::new(
        None,
        None,
        str_value(name),
    )))
}

#[test]
fn as2_get_set_variable_items() {
    let get = GetVariableActionItem::new(None, None, alloc_current(clone_id(str_value("myVar"))));
    assert_eq!(render(&GraphItem::from(get.arena_copy())), "myVar");
    assert!(GraphItem::from(get.arena_copy()).has_return_value());
    assert!(GraphItem::from(get.arena_copy()).is_variable_computed());
    assert!(!get.is_simple_value());

    let reserved =
        GetVariableActionItem::new(None, None, alloc_current(clone_id(str_value("while"))));
    assert_eq!(
        render(&GraphItem::from(reserved.arena_copy())),
        "eval(\"while\")"
    );

    let mut obfuscated =
        GetVariableActionItem::new(None, None, alloc_current(clone_id(str_value("x$1"))));
    obfuscated.print_obfuscated_name = true;
    assert_eq!(render(&GraphItem::from(obfuscated.arena_copy())), "x$1");

    let set = SetVariableActionItem::new(None, None, str_value("x"), int_value(5));
    assert_eq!(render(&GraphItem::from(set.arena_copy())), "x = 5");
    assert!(GraphItem::from(set.arena_copy()).has_side_effect());
    assert!(!GraphItem::from(set.arena_copy()).has_return_value());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        set.arena_copy()
    ))));
    let object = set.get_object();
    assert_eq!(render(&must_rc(object)), "x");
    assert_eq!(render(&must_rc(set.get_value())), "5");

    let set_reserved = SetVariableActionItem::new(None, None, str_value("while"), int_value(5));
    assert_eq!(
        render(&GraphItem::from(set_reserved.arena_copy())),
        "set(\"while\", 5)"
    );
}

#[test]
fn as2_get_set_member_items() {
    let get = GetMemberActionItem::new(None, None, variable("obj"), str_value("field"));
    assert_eq!(render(&GraphItem::from(get.arena_copy())), "obj.field");
    assert!(GraphItem::from(get.arena_copy()).has_return_value());

    let bad_member = GetMemberActionItem::new(None, None, variable("obj"), str_value("bad-name"));
    assert_eq!(
        render(&GraphItem::from(bad_member.arena_copy())),
        "obj[\"bad-name\"]"
    );

    let numeric_member = GetMemberActionItem::new(None, None, variable("obj"), int_value(5));
    assert_eq!(
        render(&GraphItem::from(numeric_member.arena_copy())),
        "obj[5]"
    );

    let set = SetMemberActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("field"),
        int_value(5),
    );
    assert_eq!(render(&GraphItem::from(set.arena_copy())), "obj.field = 5");
    assert!(GraphItem::from(set.arena_copy()).has_side_effect());
    assert!(!GraphItem::from(set.arena_copy()).has_return_value());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        set.arena_copy()
    ))));
    assert_eq!(render(&must_rc(set.get_object())), "obj.field");

    let long_object =
        SetMemberActionItem::new(None, None, int_value(3), str_value("x"), int_value(5));
    assert_eq!(
        render(&GraphItem::from(long_object.arena_copy())),
        "(3).x = 5"
    );

    let mut compound = SetMemberActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("field"),
        int_value(9),
    );
    compound.compound_operator = Some(BinaryOperator::Add);
    compound.compound_value = Some(alloc_current(clone_id(int_value(2))));
    assert_eq!(
        render(&GraphItem::from(compound.arena_copy())),
        "obj.field += 2"
    );
}

#[test]
fn as2_class_member_scope_shortening() {
    let mut members = HashSet::new();
    members.insert("field".to_string());
    let scope = As2ClassMemberScope::new(variable("MyClass"), members);
    let mut local_data = LocalDataParts::new();
    local_data.shared.as2_class_member_scope = Some(scope.clone());
    let get = GetMemberActionItem::new(None, None, variable("MyClass"), str_value("field"));
    assert!(As2ClassMemberScope::can_shorten(
        variable("MyClass"),
        str_value("field"),
        &local_data.shared,
        &local_data.state
    ));
    assert_eq!(
        render_with(
            &GraphItem::from(get.arena_copy()),
            &local_data.shared,
            &local_data.state
        ),
        "field"
    );

    local_data.shared.as2_class_member_scope = Some(scope.with_shadowed_name("field"));
    assert_eq!(
        render_with(
            &GraphItem::from(get.arena_copy()),
            &local_data.shared,
            &local_data.state
        ),
        "MyClass.field"
    );
}

#[test]
fn as2_get_set_property_items() {
    let empty_target =
        GetPropertyActionItem::new(None, None, alloc_current(clone_id(str_value(""))), 0);
    assert_eq!(render(&GraphItem::from(empty_target.arena_copy())), "_X");

    let get = GetPropertyActionItem::new(None, None, alloc_current(clone_id(variable("obj"))), 0);
    assert_eq!(
        render(&GraphItem::from(get.arena_copy())),
        "getProperty(obj, _X)"
    );
    assert!(GraphItem::from(get.arena_copy()).has_return_value());

    let set_empty = SetPropertyActionItem::new(None, None, str_value(""), 1, int_value(5));
    assert_eq!(render(&GraphItem::from(set_empty.arena_copy())), "_Y = 5");
    assert!(GraphItem::from(set_empty.arena_copy()).has_side_effect());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        set_empty.arena_copy()
    ))));

    let set = SetPropertyActionItem::new(None, None, variable("obj"), 1, int_value(5));
    assert_eq!(
        render(&GraphItem::from(set.arena_copy())),
        "setProperty(obj, _Y, 5)"
    );
    assert_eq!(render(&must_rc(set.get_object())), "getProperty(obj, _Y)");
}

#[test]
fn as2_store_register_item() {
    let define = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(1),
        alloc_current(clone_id(int_value(5))),
        true,
    );
    assert_eq!(
        render(&GraphItem::from(define.arena_copy())),
        "var reg1 = 5"
    );
    assert_eq!(
        GraphItem::from(define.arena_copy()).get_result(),
        Some(EcmaValue::Number(5.0))
    );
    assert!(GraphItem::from(define.arena_copy()).has_return_value());
    assert!(is_set_type_action_item(alloc_current(Box::new(
        define.arena_copy()
    ))));
    assert_eq!(render(&must_rc(define.get_object())), "reg1");

    let mut temporary = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(2),
        alloc_current(clone_id(int_value(7))),
        false,
    );
    temporary.temporary = true;
    assert_eq!(render(&GraphItem::from(temporary.arena_copy())), "7");

    let undefined = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(3),
        alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Undefined,
        ))),
        true,
    );
    assert_eq!(render(&GraphItem::from(undefined.arena_copy())), "var reg3");
}
