// SPDX-License-Identifier: LGPL-3.0-or-later
//! `StoreTypeAction` trait +
//! `ActionSetVariable` / `ActionStoreRegister` impls.

use std::collections::HashSet;

use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::model::constant_pool::ConstantPool;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::store_type_action::{StoreTypeAction, is_store_type_action};
use ffdec_lib::flash::action::swf4::ActionSetVariable;
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::flash::action::swf5::{ActionReturn, ActionStoreRegister};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::translate_stack::TranslateStack;

fn dv_str(s: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        s.to_string(),
    )))
}

#[test]
fn store_register_variable_name() {
    let action = ActionStoreRegister::new(3, "UTF-8");
    let stack = TranslateStack::new(None);
    let pool = ConstantPool::new(Vec::new());
    assert_eq!(
        action.get_variable_name(&HashSet::new(), &stack, &pool, None),
        Some("__register3".to_string())
    );
    assert!(is_store_type_action(action.as_any()));
}

#[test]
fn set_variable_variable_name_from_stack() {
    let action = ActionSetVariable::new();
    let pool = ConstantPool::new(Vec::new());
    let mut stack = TranslateStack::new(None);
    assert_eq!(
        action.get_variable_name(&HashSet::new(), &stack, &pool, None),
        None
    );
    stack.push(ffdec_lib::graph::item_arena::alloc_current(dv_str("myVar")));
    assert_eq!(
        action.get_variable_name(&HashSet::new(), &stack, &pool, None),
        None
    );
    stack.push(ffdec_lib::graph::item_arena::alloc_current(dv_str("value")));
    assert_eq!(
        action.get_variable_name(&HashSet::new(), &stack, &pool, None),
        Some("myVar".to_string())
    );
    assert!(is_store_type_action(action.as_any()));
    assert!(!is_store_type_action(ActionReturn::new().as_any()));
}
