// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parser/script `VariableActionItem`,
//! `As2ClassMemberScope::for_function` + `VariableActionItem`
//! path roots, and `ClassActionItem` uninitialized-var
//! detection through `this.*` variable items.

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::action::model::as2_class_member_scope::{As2ClassMemberScope, path};
use ffdec_lib::flash::action::model::clauses::class_action_item::ClassActionItem;
use ffdec_lib::flash::action::model::define_local_action_item::DefineLocalActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;
use ffdec_lib::flash::action::model::get_member_action_item::GetMemberActionItem;
use ffdec_lib::flash::action::model::get_variable_action_item::GetVariableActionItem;
use ffdec_lib::flash::action::model::set_member_action_item::SetMemberActionItem;
use ffdec_lib::flash::action::parser::script::variable_action_item::VariableActionItem;
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::{ItemId, current_arena, id_from_box, open_unit};
use ffdec_lib::graph::model::local_data::LocalData;

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by ensure_unit above"
)]
fn id(boxed: Box<dyn GraphTargetItem>) -> ItemId {
    let arena = current_arena().unwrap_or_else(|| {
        let (arena, guard) = open_unit();
        std::mem::forget(guard);
        arena
    });
    let _ = arena;
    id_from_box(boxed).expect("unit arena installed")
}

fn dv_str(s: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        s.to_string(),
    )))
}

fn func_with(name: &str, actions: Vec<Box<dyn GraphTargetItem>>) -> FunctionActionItem {
    // Install (once per test thread) the unit arena the
    // action ids reference; scope walks resolve via it.
    let arena = current_arena().unwrap_or_else(|| {
        let (arena, guard) = open_unit();
        std::mem::forget(guard);
        arena
    });
    let actions: Vec<_> = actions
        .into_iter()
        .map(|a| arena.borrow_mut().alloc(a))
        .collect();
    FunctionActionItem::new(
        None,
        None,
        name.to_string(),
        Vec::new(),
        HashMap::new(),
        actions,
        Vec::new(),
        1,
        Vec::new(),
        Vec::new(),
        false,
        Vec::new(),
        Some(Vec::new()),
    )
}

#[test]
fn variable_action_item_basics() {
    let mut item = VariableActionItem::new("myVar", None, false);
    assert_eq!(item.get_variable_name(), "myVar");
    assert_eq!(item.get_position(), -1);
    item.set_position(7);
    assert_eq!(item.get_position(), 7);
    assert!(!item.is_definition());
    assert!(item.has_return_value());
    assert!(!item.needs_semicolon());
    item.set_definition(true);
    assert!(item.is_definition());
    assert!(!item.has_return_value());
    assert!(item.needs_semicolon());
}

#[test]
fn variable_action_item_boxing() {
    let mut item = VariableActionItem::new("x", None, false);
    // Unresolved: boxing fails and nothing is boxed.
    assert!(!item.box_resolved_member());
    assert!(item.get_boxed_value().is_none());

    // Resolved without a store value: boxes the member.
    let mut item = VariableActionItem::new("x", None, false);
    item.set_resolved_member(GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(dv_str("obj")),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("field")),
    ));
    assert!(item.box_resolved_member());
    let boxed = item.get_boxed_value().expect("boxed present");
    let boxed_rc = ffdec_lib::graph::unit_arena::must_rc(boxed);
    assert!(
        boxed_rc
            .as_any()
            .downcast_ref::<GetMemberActionItem>()
            .is_some()
    );
    // Precedence synced from the boxed item.
    assert_eq!(item.base().precedence, boxed_rc.base().precedence);

    // Resolved with a store value: boxes a set-member.
    let mut item = VariableActionItem::new(
        "x",
        Some(ffdec_lib::graph::item_arena::alloc_current(dv_str(
            "stored",
        ))),
        false,
    );
    item.set_resolved_member(GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(dv_str("obj")),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("field")),
    ));
    assert!(item.box_resolved_member());
    let boxed = item.get_boxed_value().expect("boxed present");
    let boxed_rc = ffdec_lib::graph::unit_arena::must_rc(boxed);
    let set_member = boxed_rc
        .as_any()
        .downcast_ref::<SetMemberActionItem>()
        .expect("boxed set-member");
    assert_eq!(
        set_member
            .value()
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .and_then(DirectValueActionItem::get_as_string),
        Some("stored".to_string())
    );
    assert!(item.get_store_value().is_some());
}

#[test]
fn scope_path_variable_root() {
    let var_item: Box<dyn GraphTargetItem> = Box::new(VariableActionItem::new("com", None, false));
    let chained = GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(var_item),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("My")),
    );
    assert_eq!(
        path(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            chained
        ))),
        Some(vec!["com".to_string(), "My".to_string()])
    );
    let global_var: Box<dyn GraphTargetItem> =
        Box::new(VariableActionItem::new("_global", None, false));
    assert_eq!(
        path(ffdec_lib::graph::item_arena::alloc_current(global_var)),
        Some(Vec::new())
    );
}

#[test]
fn scope_for_function_shadows_params_and_locals() {
    let class_name = GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(dv_str("My")),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("Cls")),
    );
    let mut members: HashSet<String> = HashSet::new();
    members.insert("foo".to_string());
    members.insert("bar".to_string());
    members.insert("baz".to_string());
    let scope = As2ClassMemberScope::new(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(class_name)),
        members,
    );
    assert_eq!(
        scope.class_path(),
        Some(["My".to_string(), "Cls".to_string()].as_slice())
    );

    let mut function = func_with(
        "method",
        vec![
            Box::new(DefineLocalActionItem::new(
                None,
                None,
                ffdec_lib::graph::item_arena::alloc_current(dv_str("bar")),
                Some(ffdec_lib::graph::item_arena::alloc_current(dv_str("1"))),
            )),
            Box::new(func_with("innerFn", Vec::new())),
        ],
    );
    function.param_names = vec!["foo".to_string()];
    function.reg_names = HashMap::from([(1, "loc1".to_string())]);
    let scoped = scope.for_function(&function);
    assert!(scoped.shadowed().contains("foo"));
    assert!(scoped.shadowed().contains("loc1"));
    assert!(scoped.shadowed().contains("bar"));
    assert!(scoped.shadowed().contains("innerFn"));

    // canShorten: shadowed foo is blocked, unshadowed baz
    // on the class path shortens.
    let mut local_data = LocalData::empty();
    local_data.as2_class_member_scope = Some(scoped);
    let object = GetMemberActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(GetVariableActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(dv_str("My")),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(dv_str("Cls")),
    );
    let object_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(object));
    assert!(!As2ClassMemberScope::can_shorten(
        object_id,
        ffdec_lib::graph::item_arena::alloc_current(dv_str("foo")),
        &local_data
    ));
    assert!(As2ClassMemberScope::can_shorten(
        object_id,
        ffdec_lib::graph::item_arena::alloc_current(dv_str("baz")),
        &local_data
    ));
}

#[test]
fn class_uninitialized_vars_detects_this_members() {
    let this_var =
        || -> Box<dyn GraphTargetItem> { Box::new(VariableActionItem::new("this", None, false)) };
    let ctor_body: Vec<Box<dyn GraphTargetItem>> = vec![
        Box::new(GetMemberActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(this_var()),
            ffdec_lib::graph::item_arena::alloc_current(dv_str("fieldX")),
        )),
        Box::new(GetMemberActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(this_var()),
            ffdec_lib::graph::item_arena::alloc_current(dv_str("fieldY")),
        )),
    ];
    let class_item = ClassActionItem::new(
        id(Box::new(GetVariableActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(dv_str("Cls")),
        ))),
        None,
        Vec::new(),
        vec![
            (id(dv_str("fieldY")), None),
            (
                id(dv_str("Cls")),
                Some(id(Box::new(func_with("Cls", ctor_body)))),
            ),
        ],
        vec![false, false],
    );
    // fieldX is used through this.* but never declared as a
    // trait; fieldY is declared, so only fieldX remains.
    assert!(class_item.uninitialized_vars.contains("fieldX"));
    assert!(!class_item.uninitialized_vars.contains("fieldY"));
}
