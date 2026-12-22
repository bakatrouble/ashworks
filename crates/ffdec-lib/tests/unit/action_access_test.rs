// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 access-family model items
//! (get/set variable/member/property, store register,
//! class member scope).

use std::collections::HashSet;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    As2ClassMemberScope, GetMemberActionItem, GetPropertyActionItem, GetVariableActionItem,
    SetMemberActionItem, SetPropertyActionItem, SetTypeActionItem, SetVariableActionItem,
    StoreRegisterActionItem, is_set_type_action_item,
};
use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::simple_value::SimpleValue;

fn render(item: &dyn GraphTargetItem) -> String {
    render_with(item, &LocalData::new())
}

fn render_with(item: &dyn GraphTargetItem, local_data: &LocalData) -> String {
    let writer = item.tokens(local_data).render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Int(number),
    )))
}

fn str_value(text: &str) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Str(text.to_string()),
    )))
}

fn variable(name: &str) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
        None,
        None,
        str_value(name),
    )))
}

#[test]
fn as2_get_set_variable_items() {
    let get = GetVariableActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("myVar"),
        )),
    );
    assert_eq!(render(&get), "myVar");
    assert!(get.has_return_value());
    assert!(get.is_variable_computed());
    assert!(!get.is_simple_value());

    let reserved = GetVariableActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("while"),
        )),
    );
    assert_eq!(render(&reserved), "eval(\"while\")");

    let mut obfuscated = GetVariableActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("x$1"),
        )),
    );
    obfuscated.print_obfuscated_name = true;
    assert_eq!(render(&obfuscated), "x$1");

    let set = SetVariableActionItem::new(None, None, str_value("x"), int_value(5));
    assert_eq!(render(&set), "x = 5");
    assert!(set.has_side_effect());
    assert!(!set.has_return_value());
    assert!(is_set_type_action_item(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(set.arena_copy()))
    ));
    let object = set.get_object();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(object)),
        "x"
    );
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(set.get_value())),
        "5"
    );

    let set_reserved = SetVariableActionItem::new(None, None, str_value("while"), int_value(5));
    assert_eq!(render(&set_reserved), "set(\"while\",5)");
}

#[test]
fn as2_get_set_member_items() {
    let get = GetMemberActionItem::new(None, None, variable("obj"), str_value("field"));
    assert_eq!(render(&get), "obj.field");
    assert!(get.has_return_value());

    let bad_member = GetMemberActionItem::new(None, None, variable("obj"), str_value("bad-name"));
    assert_eq!(render(&bad_member), "obj[\"bad-name\"]");

    let numeric_member = GetMemberActionItem::new(None, None, variable("obj"), int_value(5));
    assert_eq!(render(&numeric_member), "obj[5]");

    let set = SetMemberActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("field"),
        int_value(5),
    );
    assert_eq!(render(&set), "obj.field = 5");
    assert!(set.has_side_effect());
    assert!(!set.has_return_value());
    assert!(is_set_type_action_item(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(set.arena_copy()))
    ));
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(set.get_object())),
        "obj.field"
    );

    let long_object =
        SetMemberActionItem::new(None, None, int_value(3), str_value("x"), int_value(5));
    assert_eq!(render(&long_object), "(3).x = 5");

    let mut compound = SetMemberActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("field"),
        int_value(9),
    );
    compound.compound_operator = Some("+".to_string());
    compound.compound_value = Some(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(2)),
    ));
    assert_eq!(render(&compound), "obj.field += 2");
}

#[test]
fn as2_class_member_scope_shortening() {
    let mut members = HashSet::new();
    members.insert("field".to_string());
    let scope = As2ClassMemberScope::new(variable("MyClass"), members);
    let mut local_data = LocalData::new();
    local_data.as2_class_member_scope = Some(scope.clone());
    let get = GetMemberActionItem::new(None, None, variable("MyClass"), str_value("field"));
    assert!(As2ClassMemberScope::can_shorten(
        variable("MyClass"),
        str_value("field"),
        &local_data
    ));
    assert_eq!(render_with(&get, &local_data), "field");

    local_data.as2_class_member_scope = Some(scope.with_shadowed_name("field"));
    assert_eq!(render_with(&get, &local_data), "MyClass.field");
}

#[test]
fn as2_get_set_property_items() {
    let empty_target = GetPropertyActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value(""),
        )),
        0,
    );
    assert_eq!(render(&empty_target), "_X");

    let get = GetPropertyActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            variable("obj"),
        )),
        0,
    );
    assert_eq!(render(&get), "getProperty(obj, _X)");
    assert!(get.has_return_value());

    let set_empty = SetPropertyActionItem::new(None, None, str_value(""), 1, int_value(5));
    assert_eq!(render(&set_empty), "_Y = 5");
    assert!(set_empty.has_side_effect());
    assert!(is_set_type_action_item(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(set_empty.arena_copy()))
    ));

    let set = SetPropertyActionItem::new(None, None, variable("obj"), 1, int_value(5));
    assert_eq!(render(&set), "setProperty(obj, _Y, 5)");
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(set.get_object())),
        "getProperty(obj, _Y)"
    );
}

#[test]
fn as2_store_register_item() {
    let define = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(1),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(5),
        )),
        true,
    );
    assert_eq!(render(&define), "var reg1 = 5");
    assert_eq!(define.get_result(), Some(EcmaValue::Number(5.0)));
    assert!(define.has_return_value());
    assert!(is_set_type_action_item(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(define.arena_copy()))
    ));
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(
            define.get_object()
        )),
        "reg1"
    );

    let mut temporary = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(2),
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(7),
        )),
        false,
    );
    temporary.temporary = true;
    assert_eq!(render(&temporary), "7");

    let undefined = StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(3),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Undefined,
        ))),
        true,
    );
    assert_eq!(render(&undefined), "var reg3");
}
