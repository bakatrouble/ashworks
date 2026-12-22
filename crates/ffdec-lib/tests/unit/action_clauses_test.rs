// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 clause model items
//! (with/ifFrameLoaded/tellTarget/interface/forIn/
//! try/class).

use ffdec_lib::flash::action::model::clauses::{
    ClassActionItem, ForInActionItem, IfFrameLoadedActionItem, InterfaceActionItem,
    TellTargetActionItem, TryActionItem, WithActionItem,
};
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    FunctionActionItem, GetMemberActionItem, GetVariableActionItem, SetVariableActionItem,
    TraceActionItem,
};
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::block::Block;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::{current_arena, id_from_box, ids_from_boxes, open_unit};
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::local_data::LocalData;

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by ensure_unit above"
)]
fn id(boxed: Box<dyn GraphTargetItem>) -> ffdec_lib::graph::item_arena::ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ffdec_lib::graph::item_arena::ItemId> {
    ensure_unit();
    ids_from_boxes(boxes)
}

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

fn trace(number: i64) -> Box<dyn GraphTargetItem> {
    Box::new(TraceActionItem::new(None, None, int_value(number)))
}

#[test]
fn as2_with_and_tell_target_clauses() {
    let with = WithActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            variable("obj"),
        )),
        ids(vec![trace(5)]),
    );
    let text = render(&with);
    assert!(text.starts_with("with(obj)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert!(!with.has_return_value());
    assert!(!with.needs_semicolon());

    let tell = TellTargetActionItem::new(
        None,
        None,
        id(ffdec_lib::graph::item_arena::clone_id(str_value("mc"))),
        ids(vec![trace(5)]),
    );
    let text = render(&tell);
    assert!(text.starts_with("tellTarget(\"mc\")"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(tell.get_subs_ref().len(), 1);
}

#[test]
fn as2_if_frame_loaded_clause() {
    let clause = IfFrameLoadedActionItem::new(
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            int_value(2),
        )),
        ids(vec![trace(5)]),
        None,
        None,
    );
    let text = render(&clause);
    assert!(text.starts_with("ifFrameLoaded(2)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(
        clause.get_frame().get_result(),
        Some(ffdec_lib::flash::EcmaValue::Number(2.0))
    );
    assert_eq!(clause.get_subs().len(), 1);
}

#[test]
fn as2_interface_clause() {
    let global_chain: Box<dyn GraphTargetItem> = Box::new(GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(GetMemberActionItem::new(
            None,
            None,
            variable("_global"),
            str_value("a"),
        ))),
        str_value("b"),
    ));
    let interface = InterfaceActionItem::new(
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("IFoo"),
        )),
        ids(vec![global_chain]),
    );
    let text = render(&interface);
    assert!(
        text.starts_with("interface IFoo extends a.b"),
        "unexpected: {text}"
    );
    assert!(!interface.needs_semicolon());
}

#[test]
fn as2_for_in_clause() {
    let loop_ref = Loop::new(1, None, None);
    let clause = ForInActionItem::new(
        None,
        None,
        loop_ref,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(SetVariableActionItem::new(
            None,
            None,
            str_value("k"),
            int_value(0),
        ))),
        variable("obj"),
        ids(vec![trace(5)]),
    );
    let text = render(&clause);
    assert!(text.starts_with("for(k in obj)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(clause.get_subs_ref().len(), 1);
}

#[test]
fn as2_try_clause() {
    let try_clause = TryActionItem::new(
        Some(ids(vec![trace(1)])),
        vec![id(ffdec_lib::graph::item_arena::clone_id(str_value("e")))],
        vec![None],
        vec![ids(vec![trace(2)])],
        Some(ids(vec![trace(3)])),
    );
    let text = render(&try_clause);
    assert!(text.contains("try"), "unexpected: {text}");
    assert!(text.contains("catch(e)"), "unexpected: {text}");
    assert!(text.contains("finally"), "unexpected: {text}");
    assert_eq!(try_clause.get_subs().len(), 3);

    let anonymous = TryActionItem::new(
        Some(ids(vec![trace(1)])),
        vec![id(ffdec_lib::graph::item_arena::clone_id(str_value("")))],
        vec![None],
        vec![ids(vec![trace(2)])],
        None,
    );
    let text = render(&anonymous);
    assert!(text.contains("catch(_loc_e_)"), "unexpected: {text}");
}

#[test]
fn as2_class_clause() {
    let mut method = FunctionActionItem::new_empty();
    method.function_name = "method".to_string();
    let class = ClassActionItem::new(
        id(ffdec_lib::graph::item_arena::clone_id(str_value("MyClass"))),
        None,
        vec![],
        vec![
            (
                id(ffdec_lib::graph::item_arena::clone_id(str_value("field"))),
                None,
            ),
            (
                id(ffdec_lib::graph::item_arena::clone_id(str_value("method"))),
                Some(id(Box::new(method))),
            ),
        ],
        vec![false, false],
    );
    let text = render(&class);
    assert!(text.contains("class MyClass"), "unexpected: {text}");
    let var_pos = text.find("var field;").expect("var field line");
    let fn_pos = text.find("function method").expect("function line");
    assert!(var_pos < fn_pos, "vars should print before methods: {text}");
    assert!(class.uninitialized_vars.is_empty());
}
