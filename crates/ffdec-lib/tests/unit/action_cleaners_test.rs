// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-80 tests:
//! `ActionDebugResolveCleaner` wrapper removal,
//! `cleanActionsForDecompilation` gating/copy
//! semantics, `ActionClassHeaderCrippler`, and
//! the `actionsToTree` wiring. FFDec's
//! `ActionDebugResolveCleanerTest` drives the
//! same shapes through its ASM parser; here the
//! equivalent action lists are built directly.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::action::action::{Action, ActionBase};
use ffdec_lib::flash::action::action_graph::translate::{
    TranslateViaGraphParams, translate_via_graph,
};
use ffdec_lib::flash::action::action_list::ActionList;
use ffdec_lib::flash::action::cleaners::{
    ActionClassHeaderCrippler, ActionDebugResolveCleaner, actions_to_tree,
    clean_actions_for_decompilation,
};
use ffdec_lib::flash::action::model::delete_action_item::DeleteActionItem;
use ffdec_lib::flash::action::model::operand_items::TraceActionItem;
use ffdec_lib::flash::action::special::ActionEnd;
use ffdec_lib::flash::action::swf4::jump_if::ActionIf;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::swf4::{ActionGetVariable, ActionPop, ActionTrace};
use ffdec_lib::flash::action::swf5::{ActionDelete, ActionGetMember, ActionSetMember};
fn push_str(text: &str) -> Box<dyn Action> {
    let values = vec![PushValue::Str(text.to_string())];
    let content: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    Box::new(ActionPush {
        base: ActionBase::new(0x96, content, "UTF-8"),
        values,
        replacement: None,
        constant_pool: None,
    })
}

fn finish(actions: &mut Vec<Box<dyn Action>>) {
    let mut address: i64 = 0;
    for action in actions.iter_mut() {
        action.set_address(address);
        address += i64::from(action.get_total_action_length());
    }
}

fn list_of(mut actions: Vec<Box<dyn Action>>) -> ActionList {
    finish(&mut actions);
    ActionList {
        actions,
        charset: "UTF-8".to_string(),
        version: 5,
        deobfuscation_mode: 0,
        file_data: Vec::new(),
    }
}

fn delete_wrapper() -> Vec<Box<dyn Action>> {
    vec![
        push_str("_global"),
        Box::new(ActionGetVariable::new()),
        push_str("__resolve"),
        Box::new(ActionDelete::new()),
        Box::new(ActionPop::new()),
    ]
}

fn restore_wrapper() -> Vec<Box<dyn Action>> {
    vec![
        push_str("_global"),
        Box::new(ActionGetVariable::new()),
        push_str("__resolve"),
        push_str("_global"),
        Box::new(ActionGetVariable::new()),
        push_str("__debugResolve"),
        Box::new(ActionGetMember::new()),
        Box::new(ActionSetMember::new()),
    ]
}

fn count_type<T: 'static>(actions: &[Box<dyn Action>]) -> usize {
    actions
        .iter()
        .filter(|a| a.as_any().downcast_ref::<T>().is_some())
        .count()
}

fn push_strings(actions: &[Box<dyn Action>]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| a.as_any().downcast_ref::<ActionPush>())
        .filter_map(|push| match push.values.as_slice() {
            [PushValue::Str(text)] => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn debug_resolve_pair_removed() {
    let mut actions = delete_wrapper();
    actions.push(push_str("kept"));
    actions.extend(restore_wrapper());
    actions.push(Box::new(ActionTrace::new()));
    actions.push(Box::new(ActionEnd::new()));
    let mut list = list_of(actions);
    let removed = ActionDebugResolveCleaner.clean(&mut list);
    assert!(removed);
    assert_eq!(push_strings(&list.actions), vec!["kept".to_string()]);
    assert_eq!(count_type::<ActionDelete>(&list.actions), 0);
    assert_eq!(count_type::<ActionTrace>(&list.actions), 1);
}

#[test]
fn debug_resolve_unmatched_kept() {
    let mut actions = delete_wrapper();
    actions.push(push_str("kept"));
    actions.push(Box::new(ActionTrace::new()));
    actions.push(Box::new(ActionEnd::new()));
    let mut list = list_of(actions);
    let removed = ActionDebugResolveCleaner.clean(&mut list);
    assert!(!removed);
    assert_eq!(count_type::<ActionDelete>(&list.actions), 1);
    assert_eq!(list.actions.len(), 8);
}

#[test]
fn debug_resolve_nested_wrappers_removed() {
    let mut actions = delete_wrapper();
    actions.extend(delete_wrapper());
    actions.push(push_str("read"));
    actions.extend(restore_wrapper());
    actions.extend(restore_wrapper());
    actions.push(Box::new(ActionTrace::new()));
    actions.push(Box::new(ActionEnd::new()));
    let mut list = list_of(actions);
    assert!(ActionDebugResolveCleaner.clean(&mut list));
    assert_eq!(push_strings(&list.actions), vec!["read".to_string()]);
    assert_eq!(count_type::<ActionDelete>(&list.actions), 0);
}

#[test]
fn clean_actions_gating_and_original_preserved() {
    // No DefineFunction/Delete: input returned as-is.
    let plain: Vec<Box<dyn Action>> = vec![
        push_str("x"),
        Box::new(ActionTrace::new()),
        Box::new(ActionEnd::new()),
    ];
    let mut plain = plain;
    finish(&mut plain);
    let first_key = std::ptr::addr_of!(*plain[0]).cast::<()>() as usize;
    let out = clean_actions_for_decompilation(plain, 5, "test", "UTF-8");
    assert_eq!(out.len(), 3);
    assert_eq!(
        std::ptr::addr_of!(*out[0]).cast::<()>() as usize,
        first_key,
        "ungated input boxes are returned unchanged (Java same list)"
    );

    // Delete present: cleaned copy returned, original intact.
    let mut actions = delete_wrapper();
    actions.extend(restore_wrapper());
    actions.push(Box::new(ActionTrace::new()));
    actions.push(Box::new(ActionEnd::new()));
    finish(&mut actions);
    assert_eq!(count_type::<ActionDelete>(&actions), 1);
    let cleaned = clean_actions_for_decompilation(actions, 5, "test", "UTF-8");
    assert_eq!(count_type::<ActionDelete>(&cleaned), 0);
    // Virtual addresses filled on the cleaned copy.
    for action in &cleaned {
        assert_eq!(action.get_virtual_address(), action.get_address());
    }
}

#[test]
fn crippler_replaces_leading_if_with_pop() {
    // Push 1; If -> Pop; Push "x"; Pop; Trace; End.
    let mut actions: Vec<Box<dyn Action>> = vec![
        push_str("1"),
        Box::new(ActionIf::new(0, "UTF-8")),
        push_str("x"),
        Box::new(ActionPop::new()),
        Box::new(ActionTrace::new()),
        Box::new(ActionEnd::new()),
    ];
    finish(&mut actions);
    // If at index 1 targets the Pop at index 3.
    let target = actions[3].get_address();
    let if_action = actions[1]
        .as_any_mut()
        .downcast_mut::<ActionIf>()
        .expect("if fixture");
    let offset = i32::try_from(
        target - if_action.base.address - i64::from(if_action.get_total_action_length()),
    )
    .unwrap_or(i32::MAX);
    if_action.set_jump_offset(offset);
    let mut list = ActionList {
        actions,
        charset: "UTF-8".to_string(),
        version: 5,
        deobfuscation_mode: 0,
        file_data: Vec::new(),
    };
    ActionClassHeaderCrippler.action_list_parsed(&mut list);
    assert_eq!(count_type::<ActionIf>(&list.actions), 0);
    assert_eq!(count_type::<ActionPop>(&list.actions), 2);
    assert!(
        list.actions[1]
            .as_any()
            .downcast_ref::<ActionPop>()
            .is_some()
    );
}

fn params_for(actions: Vec<Box<dyn Action>>) -> TranslateViaGraphParams {
    TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: false,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(actions)),
        version: 5,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    }
}

#[test]
fn actions_to_tree_cleans_wrappers_and_preserves_input() {
    let mut actions = delete_wrapper();
    actions.push(push_str("kept"));
    actions.extend(restore_wrapper());
    actions.push(Box::new(ActionTrace::new()));
    actions.push(Box::new(ActionEnd::new()));
    finish(&mut actions);
    let params = params_for(actions);
    let result = actions_to_tree(&params);
    let items = match result {
        Ok((items, _captured)) => items,
        Err(failure) => {
            // Single retry with the collected payload,
            // mirroring the detector entry pattern.
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    };
    assert!(items.iter().any(|item| {
        matches!(item, ffdec_lib::ir::Stmt::Expr(expr) if matches!(&expr.kind, ffdec_lib::ir::ExprKind::Call { callee, .. } if matches!(&callee.kind, ffdec_lib::ir::ExprKind::NameExpr { text, .. } if text.as_ref() == "trace")))
    }));
    assert!(!items.iter().any(|item| {
        matches!(item, ffdec_lib::ir::Stmt::Expr(expr) if matches!(expr.kind, ffdec_lib::ir::ExprKind::Member { .. } | ffdec_lib::ir::ExprKind::Index { .. }))
    }));
    // The input code cell still holds the original
    // actions (cleaning worked on a copy).
    let code = params.code.borrow();
    assert_eq!(count_type::<ActionDelete>(&code), 1);
    let _ = items.len();
}
