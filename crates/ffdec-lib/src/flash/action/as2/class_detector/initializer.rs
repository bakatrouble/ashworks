// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sequenced static initializers of
//! `ActionScript2ClassDetector` (Java
//! `canMoveInitializerExpression`,
//! `getSequencedStaticInitializer`).

use std::collections::HashSet;

use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::define_local_action_item::DefineLocalActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::exit_items::ReturnActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::helpers::visit_recursively;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

use super::path::direct_string;

/// Read-only visitor for `canMoveInitializerExpression`
/// (Java anonymous `AbstractGraphTargetVisitor`).
struct CanMoveVisitor<'a> {
    valid: bool,
    names: &'a mut HashSet<String>,
}

impl GraphTargetVisitorInterface for CanMoveVisitor<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        if temp_index_of(item).is_some()
            || item.as_any().downcast_ref::<TemporaryRegister>().is_some()
            || item.as_any().downcast_ref::<FunctionActionItem>().is_some()
            || item
                .as_any()
                .downcast_ref::<StoreRegisterActionItem>()
                .is_some()
        {
            self.valid = false;
            return false;
        }
        if let Some(value) = item.as_any().downcast_ref::<DirectValueActionItem>() {
            if matches!(value.value, PushValue::Register(_)) {
                self.valid = false;
            }
            if value.is_string()
                && let Some(s) = value.get_as_string()
            {
                self.names.insert(s);
            }
        }
        if let Some(get_var) = item.as_any().downcast_ref::<GetVariableActionItem>()
            && (direct_string(get_var.name.as_ref())
                .is_none_or(|s| s == "arguments" || s == "super"))
        {
            self.valid = false;
        }
        if let Some(call) = item.as_any().downcast_ref::<CallFunctionActionItem>()
            && (direct_string(call.function_name.as_ref()).is_none_or(|s| s == "eval"))
        {
            self.valid = false;
        }
        true
    }
}

/// Whether an initializer expression may be moved into a
/// wrapper function (Java
/// `canMoveInitializerExpression`); literal string names
/// seen are collected into `names`.
pub(super) fn can_move_initializer_expression(
    expression: &dyn GraphTargetItem,
    names: &mut HashSet<String>,
) -> bool {
    let mut visitor = CanMoveVisitor { valid: true, names };
    if visitor.visit(expression) {
        visit_recursively(expression, &mut visitor);
    }
    visitor.valid
}

/// Shared-temporary scan visitor (Java anonymous visitor
/// in `getSequencedStaticInitializer`).
struct SharedTempVisitor {
    shared: bool,
    value_index: i32,
    receiver_index: i32,
}

impl GraphTargetVisitorInterface for SharedTempVisitor {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        if item.as_any().downcast_ref::<FunctionActionItem>().is_some() {
            return false;
        }
        if let Some(index) = temp_index_of(item)
            && (index == self.value_index || index == self.receiver_index)
        {
            self.shared = true;
            return false;
        }
        true
    }
}

/// Combines a saved class receiver, setup calls, a saved
/// field value, and cleanup calls into one initializer,
/// without modifying the input commands (Java
/// `getSequencedStaticInitializer`); returns the member
/// index and the synthesized set-member assignment.
#[allow(
    clippy::too_many_lines,
    reason = "Java sequenced-initializer scan kept sequential"
)]
#[must_use]
pub fn get_sequenced_static_initializer(
    parts: &[Box<dyn GraphTargetItem>],
    start: usize,
    class_reg: i32,
) -> Option<(usize, Box<SetMemberActionItem>)> {
    let receiver = parts
        .get(start)
        .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())?;
    let receiver_value = receiver.value()?;
    let receiver_temp: &TemporaryRegister = receiver_value
        .as_any()
        .downcast_ref::<TemporaryRegister>()?;
    if receiver_temp.get_reg_id() != class_reg {
        return None;
    }
    let receiver_index = receiver.temp_index;
    let mut initializer: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    let mut saved: Option<Box<SetTemporaryItem>> = None;
    let mut saved_position: usize = 0;
    let mut names: HashSet<String> = HashSet::new();
    for i in (start + 1)..parts.len() {
        let item = &parts[i];
        if let Some(set_temp) = item.as_any().downcast_ref::<SetTemporaryItem>()
            && saved.is_none()
        {
            let saved_value = set_temp.value()?;
            if !can_move_initializer_expression(saved_value, &mut names) {
                return None;
            }
            saved_position = initializer.len();
            saved = Some(Box::new(set_temp.clone()));
            initializer.push(item.clone_box());
        } else if item
            .as_any()
            .downcast_ref::<CallFunctionActionItem>()
            .is_some()
            && can_move_initializer_expression(item.as_ref(), &mut names)
        {
            initializer.push(item.clone_box());
        } else if let Some(member) = item.as_any().downcast_ref::<SetMemberActionItem>()
            && saved.is_some()
        {
            let saved_box = saved.as_ref()?;
            let saved_value = saved_box.value()?;
            let member_object_temp = member
                .object
                .as_any()
                .downcast_ref::<TemporaryItem>()
                .map(|temp| temp.temp_index);
            if member_object_temp != Some(receiver_index)
                || !member.value().value_equals(saved_value)
                || member.compound_operator.is_some()
                || direct_string(member.object_name.as_ref()).is_none()
            {
                return None;
            }
            // Do not move shared temporary bindings into a
            // new function.
            for later in &parts[(i + 1)..] {
                let mut visitor = SharedTempVisitor {
                    shared: false,
                    value_index: saved_box.temp_index,
                    receiver_index,
                };
                if visitor.visit(later.as_ref()) {
                    visit_recursively(later.as_ref(), &mut visitor);
                }
                if visitor.shared {
                    return None;
                }
            }
            let mut name = format!("_temp_{}", saved_box.temp_index);
            while names.contains(&name) {
                name.push('_');
            }
            let define_local = DefineLocalActionItem::new(
                saved_box.get_src(),
                saved_box.get_line_start_item(),
                Box::new(DirectValueActionItem::new_value(PushValue::Str(
                    name.clone(),
                ))),
                Some(saved_value.clone_box()),
            );
            initializer[saved_position] = Box::new(define_local);
            initializer.push(Box::new(ReturnActionItem::new(
                member.get_src(),
                member.get_line_start_item(),
                Box::new(GetVariableActionItem::new(
                    None,
                    None,
                    Box::new(DirectValueActionItem::new_value(PushValue::Str(
                        name.clone(),
                    ))),
                )),
            )));
            // AS2 has no static initializer blocks. Use an
            // immediately invoked function to keep the
            // value across the cleanup calls.
            let function = FunctionActionItem::new(
                None,
                None,
                String::new(),
                Vec::new(),
                std::collections::HashMap::new(),
                initializer,
                Vec::new(),
                1,
                Vec::new(),
                Vec::new(),
                false,
                Vec::new(),
                Some(Vec::new()),
            );
            let arguments: Vec<Box<dyn GraphTargetItem>> =
                vec![Box::new(GetVariableActionItem::new(
                    None,
                    None,
                    Box::new(DirectValueActionItem::new_value(PushValue::Str(
                        "this".to_string(),
                    ))),
                ))];
            let value: Box<dyn GraphTargetItem> = Box::new(CallMethodActionItem::new(
                None,
                None,
                Box::new(function),
                Box::new(DirectValueActionItem::new_value(PushValue::Str(
                    "call".to_string(),
                ))),
                arguments,
            ));
            let result = SetMemberActionItem::new(
                member.get_src(),
                member.get_line_start_item(),
                receiver_value.clone_box(),
                member.object_name.clone_box(),
                value,
            );
            return Some((i, Box::new(result)));
        } else {
            return None;
        }
    }
    None
}
