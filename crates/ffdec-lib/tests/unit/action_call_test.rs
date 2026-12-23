// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 call-family model items
//! (call function/method, new object/method, init
//! array/object, function).

use ffdec_lib::flash::action::model::function_action_item::FunctionActionItemArgs;
use std::collections::HashMap;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    CallFunctionActionItem, CallMethodActionItem, FunctionActionItem, GetVariableActionItem,
    InitArrayActionItem, InitObjectActionItem, NewMethodActionItem, NewObjectActionItem,
    SetVariableActionItem,
};
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::clone_id;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::local_data::LocalDataParts;

fn render(item: &GraphItem) -> String {
    let local_data = LocalDataParts::new();
    let writer = item
        .tokens(&local_data.shared, &local_data.state)
        .render_as3();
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
fn as2_call_function_item() {
    let call = CallFunctionActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("foo"))),
        vec![
            alloc_current(clone_id(int_value(1))),
            alloc_current(clone_id(int_value(2))),
        ],
    );
    assert_eq!(render(&GraphItem::from(call.arena_copy())), "foo(1, 2)");
    assert!(GraphItem::from(call.arena_copy()).has_return_value());
    assert!(GraphItem::from(call.arena_copy()).has_side_effect());
    assert_eq!(GraphItem::from(call.arena_copy()).get_result(), None);

    let mut resolved = CallFunctionActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("foo"))),
        vec![],
    );
    resolved.calculated_function = Some(alloc_current(clone_id(int_value(9))));
    assert_eq!(
        GraphItem::from(resolved.arena_copy()).get_result(),
        Some(EcmaValue::Number(9.0))
    );
    assert!(GraphItem::from(resolved.arena_copy()).is_compile_time());
}

#[test]
fn as2_call_method_item() {
    let call = CallMethodActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("method"),
        vec![alloc_current(clone_id(int_value(1)))],
    );
    assert_eq!(render(&GraphItem::from(call.arena_copy())), "obj.method(1)");
    assert!(GraphItem::from(call.arena_copy()).has_side_effect());

    let blank = CallMethodActionItem::new(
        None,
        None,
        variable("obj"),
        alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Undefined,
        ))),
        vec![alloc_current(clone_id(int_value(1)))],
    );
    assert_eq!(render(&GraphItem::from(blank.arena_copy())), "obj(1)");

    let bad_name =
        CallMethodActionItem::new(None, None, variable("obj"), str_value("bad-name"), vec![]);
    assert_eq!(
        render(&GraphItem::from(bad_name.arena_copy())),
        "obj[\"bad-name\"]()"
    );
}

#[test]
fn as2_new_object_and_method_items() {
    let new_object = NewObjectActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("Foo"))),
        vec![
            alloc_current(clone_id(int_value(1))),
            alloc_current(clone_id(int_value(2))),
        ],
    );
    assert_eq!(
        render(&GraphItem::from(new_object.arena_copy())),
        "new Foo(1,2)"
    );
    assert!(GraphItem::from(new_object.arena_copy()).has_return_value());

    let new_method = NewMethodActionItem::new(
        None,
        None,
        variable("obj"),
        str_value("Method"),
        vec![alloc_current(clone_id(int_value(1)))],
    );
    assert_eq!(
        render(&GraphItem::from(new_method.arena_copy())),
        "new obj.Method(1)"
    );

    let blank = NewMethodActionItem::new(None, None, variable("obj"), str_value(""), vec![]);
    assert_eq!(render(&GraphItem::from(blank.arena_copy())), "new obj()");
}

#[test]
fn as2_init_array_and_object_items() {
    let array = InitArrayActionItem::new(
        None,
        None,
        vec![
            alloc_current(clone_id(int_value(1))),
            alloc_current(clone_id(int_value(2))),
        ],
    );
    assert_eq!(render(&GraphItem::from(array.arena_copy())), "[1, 2]");
    assert!(!GraphItem::from(array.arena_copy()).has_side_effect());

    let side_effect = InitArrayActionItem::new(
        None,
        None,
        vec![alloc_current(Box::new(SetVariableActionItem::new(
            None,
            None,
            str_value("x"),
            int_value(1),
        )))],
    );
    assert!(GraphItem::from(side_effect.arena_copy()).has_side_effect());

    let object = InitObjectActionItem::new(
        None,
        None,
        vec![
            alloc_current(clone_id(str_value("a"))),
            alloc_current(clone_id(str_value("b"))),
        ],
        vec![
            alloc_current(clone_id(int_value(1))),
            alloc_current(clone_id(int_value(2))),
        ],
    );
    assert_eq!(
        render(&GraphItem::from(object.arena_copy())),
        "{b: 2, a: 1}"
    );

    let non_simple = InitObjectActionItem::new(
        None,
        None,
        vec![alloc_current(clone_id(variable("obj")))],
        vec![alloc_current(clone_id(int_value(1)))],
    );
    assert_eq!(
        render(&GraphItem::from(non_simple.arena_copy())),
        "{(obj): 1}"
    );
}

#[test]
fn as2_function_item() {
    let function = FunctionActionItem::new(FunctionActionItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "foo".to_string(),
        param_names: vec!["a".to_string(), String::new()],
        reg_names: HashMap::new(),
        actions: vec![],
        constants: vec![],
        reg_start: 1,
        variables: vec![],
        inner_functions: vec![],
        has_eval: false,
        param_positions: vec![],
        param_registers: None,
    });
    // Formatting-only diff accepted with the token migration:
    // the multiline quote template collapses the empty body
    // block to `{}` (the old writer emitted a newline inside).
    assert_eq!(
        render(&GraphItem::from(function.arena_copy())),
        "function foo(a, reg2) {\n}"
    );
    assert!(!GraphItem::from(function.arena_copy()).has_return_value());
    assert!(GraphItem::from(function.arena_copy()).has_side_effect());
    assert_eq!(
        GraphItem::from(function.arena_copy()).get_result(),
        Some(EcmaValue::Number(0.0))
    );
    assert!(!GraphItem::from(function.arena_copy()).needs_semicolon());
    assert!(GraphItem::from(function.arena_copy()).needs_new_line());

    let mut getter = FunctionActionItem::new_empty();
    getter.function_name = "__get__x".to_string();
    getter.is_getter = true;
    assert!(render(&GraphItem::from(getter.arena_copy())).starts_with("function get x("));

    let mut with_registers = FunctionActionItem::new_empty();
    with_registers.param_names = vec![String::new()];
    with_registers.param_registers = Some(vec![5]);
    assert!(render(&GraphItem::from(with_registers.arena_copy())).contains("(reg5)"));
}
