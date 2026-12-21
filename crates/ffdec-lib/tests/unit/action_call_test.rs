// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 call-family model items
//! (call function/method, new object/method, init
//! array/object, function).

use std::collections::HashMap;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    CallFunctionActionItem, CallMethodActionItem, FunctionActionItem, GetVariableActionItem,
    InitArrayActionItem, InitObjectActionItem, NewMethodActionItem, NewObjectActionItem,
    SetVariableActionItem,
};
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;

fn render(item: &dyn GraphTargetItem) -> String {
    let local_data = LocalData::new();
    let writer = item.tokens(&local_data).render_as3();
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
fn as2_call_function_item() {
    let call = CallFunctionActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("foo"),
        )),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(1),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(2),
            )),
        ],
    );
    assert_eq!(render(&call), "foo(1,2)");
    assert!(call.has_return_value());
    assert!(call.has_side_effect());
    assert_eq!(call.get_result(), None);

    let mut resolved = CallFunctionActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("foo"),
        )),
        vec![],
    );
    resolved.calculated_function = Some(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(9)),
    ));
    assert_eq!(resolved.get_result(), Some(EcmaValue::Number(9.0)));
    assert!(resolved.is_compile_time());
}

#[test]
fn as2_call_method_item() {
    let call = CallMethodActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("method"),
        vec![ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(1)),
        )],
    );
    assert_eq!(render(&call), "obj.method(1)");
    assert!(call.has_side_effect());

    let blank = CallMethodActionItem::new(
        None,
        None,
        variable("obj"),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Undefined,
        ))),
        vec![ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(1)),
        )],
    );
    assert_eq!(render(&blank), "obj(1)");

    let bad_name =
        CallMethodActionItem::new(None, None, variable("obj"), str_value("bad-name"), vec![]);
    assert_eq!(render(&bad_name), "obj[\"bad-name\"]()");
}

#[test]
fn as2_new_object_and_method_items() {
    let new_object = NewObjectActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("Foo"),
        )),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(1),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(2),
            )),
        ],
    );
    assert_eq!(render(&new_object), "new Foo(1,2)");
    assert!(new_object.has_return_value());

    let new_method = NewMethodActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("Method"),
        vec![ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(1)),
        )],
    );
    assert_eq!(render(&new_method), "new obj.Method(1)");

    let blank = NewMethodActionItem::new(None, None, variable("obj"), str_value(""), vec![]);
    assert_eq!(render(&blank), "new obj()");
}

#[test]
fn as2_init_array_and_object_items() {
    let array = InitArrayActionItem::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(1),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(2),
            )),
        ],
    );
    assert_eq!(render(&array), "[1,2]");
    assert!(!array.has_side_effect());

    let side_effect = InitArrayActionItem::new(
        None,
        None,
        vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(
            SetVariableActionItem::new(None, None, str_value("x"), int_value(1)),
        ))],
    );
    assert!(side_effect.has_side_effect());

    let object = InitObjectActionItem::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                str_value("a"),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                str_value("b"),
            )),
        ],
        vec![
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(1),
            )),
            ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
                int_value(2),
            )),
        ],
    );
    assert_eq!(render(&object), "{b:2,a:1}");

    let non_simple = InitObjectActionItem::new(
        None,
        None,
        vec![ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(variable("obj")),
        )],
        vec![ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(int_value(1)),
        )],
    );
    assert_eq!(render(&non_simple), "{(obj):1}");
}

#[test]
fn as2_function_item() {
    let function = FunctionActionItem::new(
        None,
        None,
        "foo".to_string(),
        vec!["a".to_string(), String::new()],
        HashMap::new(),
        vec![],
        vec![],
        1,
        vec![],
        vec![],
        false,
        vec![],
        None,
    );
    // Formatting-only diff accepted with the token migration:
    // the multiline quote template collapses the empty body
    // block to `{}` (the old writer emitted a newline inside).
    assert_eq!(render(&function), "function foo(a, reg2) {}");
    assert!(!function.has_return_value());
    assert!(function.has_side_effect());
    assert_eq!(function.get_result(), Some(EcmaValue::Number(0.0)));
    assert!(!function.needs_semicolon());
    assert!(function.needs_new_line());

    let mut getter = FunctionActionItem::new_empty();
    getter.function_name = "__get__x".to_string();
    getter.is_getter = true;
    assert!(render(&getter).starts_with("function get x("));

    let mut with_registers = FunctionActionItem::new_empty();
    with_registers.param_names = vec![String::new()];
    with_registers.param_registers = Some(vec![5]);
    assert!(render(&with_registers).contains("(reg5)"));
}
