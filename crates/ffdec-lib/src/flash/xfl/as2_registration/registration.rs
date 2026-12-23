// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Object.registerClass` scan (Java
//! `As2ComponentConverter.hasRegistration`).
//! Step-7 flip onto IR statements.

use crate::flash::action::reader::read_action_list_from_bytes;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::ir::{ExprKind, ExprRef, Stmt};

use super::literal::{literal_expr, literal_name_expr};
use super::tree_for;

/// Whether the character's init script registers
/// the component class (Java `hasRegistration`).
#[must_use]
pub fn has_registration(swf: &Swf, character_id: i32, definition: &ComponentDefinition) -> bool {
    for tag in &swf.tags {
        let ResolvedTag::DoInitAction(init) = tag else {
            continue;
        };
        if init.sprite_id != character_id {
            continue;
        }
        let Some(tree) = tree_for(
            read_action_list_from_bytes(&init.action_bytes.get_range_data(), swf.version),
            swf.version,
            true,
        ) else {
            continue;
        };
        for item in &tree {
            if registration_matches(item, definition) {
                return true;
            }
        }
    }
    false
}

/// One top-level `Object.registerClass(...)` call
/// registering `definition` (Java loop body).
fn registration_matches(stmt: &Stmt, definition: &ComponentDefinition) -> bool {
    let Stmt::Expr(expr) = stmt else {
        return false;
    };
    let ExprKind::CallMethod {
        receiver,
        method,
        args,
    } = &expr.kind
    else {
        return false;
    };
    let ExprKind::GetVariable { name, .. } = &receiver.kind else {
        return false;
    };
    if literal_name_expr(name).as_deref() != Some("Object")
        || method.as_ref() != "registerClass"
        || args.len() != 2
        || literal_expr(&args[0]).as_ref() != Some(&definition.export_name)
    {
        return false;
    }
    let target = &args[1];
    if definition.legacy
        && let ExprKind::GetVariable { name, .. } = &target.kind
        && literal_name_expr(name).as_deref() == Some(definition.class_name.as_str())
    {
        return true;
    }
    if let ExprKind::Call { callee, args, .. } = &target.kind
        && matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "eval")
        && args.len() == 1
        && literal_expr(&args[0]).as_deref() == Some(definition.class_name.as_str())
    {
        return true;
    }
    // Dotted path: GetVariable root + member
    // chain (Java `members` list, prepend order).
    let mut members: Vec<String> = Vec::new();
    let mut current: &ExprRef = target;
    loop {
        match &current.kind {
            ExprKind::Member {
                base: Some(base),
                display,
                ..
            } => {
                members.insert(0, display.to_string());
                current = base;
            }
            ExprKind::GetVariable { name, .. } => {
                let Some(root) = literal_name_expr(name) else {
                    return false;
                };
                members.insert(0, root);
                break;
            }
            _ => return false,
        }
    }
    members.join(".") == definition.class_name
}
