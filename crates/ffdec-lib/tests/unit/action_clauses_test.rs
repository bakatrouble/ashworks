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
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::clone_id;
use ffdec_lib::graph::item_arena::{current_arena, id_from_box, ids_from_boxes, open_unit};
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::ir::convert::convert_top_level_items;

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: GraphItem) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<GraphItem>) -> Vec<ItemId> {
    ensure_unit();
    ids_from_boxes(boxes)
}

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

fn trace(number: i64) -> GraphItem {
    GraphItem::from(TraceActionItem::new(None, None, int_value(number)))
}

#[test]
fn as2_with_and_tell_target_clauses() {
    let with = WithActionItem::new(
        None,
        None,
        alloc_current(clone_id(variable("obj"))),
        ids(vec![trace(5)]),
    );
    let text = render(&GraphItem::from(with.arena_copy()));
    assert!(text.starts_with("with (obj)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert!(!GraphItem::from(with.arena_copy()).has_return_value());
    assert!(!GraphItem::from(with.arena_copy()).needs_semicolon());

    let tell = TellTargetActionItem::new(
        None,
        None,
        id(clone_id(str_value("mc"))),
        ids(vec![trace(5)]),
    );
    let text = render(&GraphItem::from(tell.arena_copy()));
    assert!(
        text.starts_with("tellTarget (\"mc\")"),
        "unexpected: {text}"
    );
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(tell.get_subs_ref().len(), 1);
}

#[test]
fn as2_if_frame_loaded_clause() {
    let clause = IfFrameLoadedActionItem::new(
        alloc_current(clone_id(int_value(2))),
        ids(vec![trace(5)]),
        None,
        None,
    );
    let text = render(&GraphItem::from(clause.arena_copy()));
    assert!(text.starts_with("ifFrameLoaded (2)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(
        clause.get_frame().get_result(),
        Some(ffdec_lib::flash::EcmaValue::Number(2.0))
    );
    assert_eq!(clause.get_subs().len(), 1);
}

#[test]
fn as2_interface_clause() {
    let global_chain: GraphItem = GraphItem::from(Box::new(GetMemberActionItem::new(
        None,
        None,
        alloc_current(Box::new(GetMemberActionItem::new(
            None,
            None,
            variable("_global"),
            str_value("a"),
        ))),
        str_value("b"),
    )));
    let interface = InterfaceActionItem::new(
        alloc_current(clone_id(str_value("IFoo"))),
        ids(vec![global_chain]),
    );
    let text = render(&GraphItem::from(interface.arena_copy()));
    assert!(
        text.starts_with("interface IFoo extends a.b"),
        "unexpected: {text}"
    );
    assert!(!GraphItem::from(interface.arena_copy()).needs_semicolon());
}

#[test]
fn as2_for_in_clause() {
    let loop_ref = Loop::new(1, None, None);
    let clause = ForInActionItem::new(
        None,
        None,
        loop_ref,
        alloc_current(Box::new(SetVariableActionItem::new(
            None,
            None,
            str_value("k"),
            int_value(0),
        ))),
        variable("obj"),
        ids(vec![trace(5)]),
    );
    let text = render(&GraphItem::from(clause.arena_copy()));
    assert!(text.starts_with("for (k in obj)"), "unexpected: {text}");
    assert!(text.contains("trace(5)"), "unexpected: {text}");
    assert_eq!(clause.get_subs_ref().len(), 1);
}

#[test]
fn as2_try_clause() {
    let try_clause = TryActionItem::new(
        Some(ids(vec![trace(1)])),
        vec![id(clone_id(str_value("e")))],
        vec![None],
        vec![ids(vec![trace(2)])],
        Some(ids(vec![trace(3)])),
    );
    let text = render(&GraphItem::from(try_clause.arena_copy()));
    assert!(text.contains("try"), "unexpected: {text}");
    assert!(text.contains("catch (e)"), "unexpected: {text}");
    assert!(text.contains("finally"), "unexpected: {text}");
    assert_eq!(try_clause.get_subs().len(), 3);

    let anonymous = TryActionItem::new(
        Some(ids(vec![trace(1)])),
        vec![id(clone_id(str_value("")))],
        vec![None],
        vec![ids(vec![trace(2)])],
        None,
    );
    let text = render(&GraphItem::from(anonymous.arena_copy()));
    assert!(text.contains("catch (_loc_e_)"), "unexpected: {text}");
}

#[test]
fn clause_items_convert_to_clause_stmts() {
    // With/tellTarget/ifFrameLoaded items convert through the
    // stmt clause arms (regression: the arms took `&dyn Any`,
    // never matched the enum item, and fell back to text).
    use ffdec_lib::ir::{Dialect, Stmt};

    fn convert_one(item_id: ItemId) -> Stmt {
        let parts = LocalDataParts::new();
        let (body, _report) =
            convert_top_level_items(&[item_id], &parts.shared, &parts.state, Dialect::As2);
        body.stmts.into_iter().next().expect("one converted stmt")
    }

    let with_id = alloc_current(Box::new(WithActionItem::new(
        None,
        None,
        alloc_current(clone_id(variable("obj"))),
        ids(vec![trace(5)]),
    )));
    assert!(
        matches!(convert_one(with_id), Stmt::With { .. }),
        "WithActionItem should convert to Stmt::With"
    );

    let tell_id = alloc_current(Box::new(TellTargetActionItem::new(
        None,
        None,
        alloc_current(clone_id(str_value("mc"))),
        ids(vec![trace(5)]),
    )));
    assert!(
        matches!(convert_one(tell_id), Stmt::As2TellTarget { .. }),
        "TellTargetActionItem should convert to Stmt::As2TellTarget"
    );

    let frame_id = alloc_current(Box::new(IfFrameLoadedActionItem::new(
        alloc_current(clone_id(int_value(2))),
        ids(vec![trace(5)]),
        None,
        None,
    )));
    assert!(
        matches!(convert_one(frame_id), Stmt::As2IfFrameLoaded { .. }),
        "IfFrameLoadedActionItem should convert to Stmt::As2IfFrameLoaded"
    );
}

#[test]
fn as2_class_clause() {
    let mut method = FunctionActionItem::new_empty();
    method.function_name = "method".to_string();
    let class = ClassActionItem::new(
        id(clone_id(str_value("MyClass"))),
        None,
        vec![],
        vec![
            (id(clone_id(str_value("field"))), None),
            (
                id(clone_id(str_value("method"))),
                Some(id(GraphItem::from(method))),
            ),
        ],
        vec![false, false],
    );
    let text = render(&GraphItem::from(class.arena_copy()));
    assert!(text.contains("class MyClass"), "unexpected: {text}");
    let var_pos = text.find("var field;").expect("var field line");
    let fn_pos = text.find("function method").expect("function line");
    assert!(var_pos < fn_pos, "vars should print before methods: {text}");
    assert!(class.uninitialized_vars.is_empty());
}
