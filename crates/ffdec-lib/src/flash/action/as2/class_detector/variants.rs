// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkIfVariants` of `ActionScript2ClassDetector`:
//! the two compiler class-definition guard shapes around
//! `checkClassContent`.

use std::collections::HashMap;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::unary_op::UnaryOp;

use super::content::check_class_content;
use super::path::{expand_ternars, get_members_path, get_without_global, is_member_of_path};

/// Checks both guard variants at `pos` (Java
/// `checkIfVariants`); true when a class/interface was
/// detected.
#[allow(clippy::too_many_lines, reason = "Java variant-1 scan kept sequential")]
pub(super) fn check_if_variants(
    uninitialized_class_traits: &UninitializedClassTraits,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    variables: &HashMap<String, Box<dyn GraphTargetItem>>,
    pos: usize,
    script_path: &str,
) -> bool {
    expand_ternars(commands);

    /*
        Variant 1:

        if(!_global.a)
        {
           _global.a = new Object();
        }
        §§pop();
        if(!_global.a.b)
        {
           _global.a.b = new Object();
        }
        §§pop();
        if(!_global.a.b.c)
        {
           _global.a.b.c = new Object();
        }
        §§pop();
        if(!_global.a.b.c.D)
        {
            ..class_content...
        }
        §§pop();
    */
    let mut path_to_search_variant1: Vec<String> = vec!["_global".to_string()];
    let mut check_pos = pos;
    while check_pos < commands.len() {
        let Some(if_item) = commands[check_pos]
            .as_any()
            .downcast_ref::<IfItem>()
            .cloned()
        else {
            break;
        };
        let Some(not_item) = if_item
            .expression
            .as_any()
            .downcast_ref::<NotItem>()
            .cloned()
        else {
            break;
        };
        let cond_type = not_item.get_not_coerced_value();
        let mut new_member_name = String::new();
        if !is_member_of_path(
            cond_type.as_ref(),
            &path_to_search_variant1,
            &mut new_member_name,
        ) {
            break;
        }
        path_to_search_variant1.push(new_member_name);

        let is_setup_assign = if_item.on_true.len() == 1
            && if_item.on_true[0]
                .as_any()
                .downcast_ref::<SetMemberActionItem>()
                .is_some_and(|sm| {
                    sm.value()
                        .as_any()
                        .downcast_ref::<NewObjectActionItem>()
                        .is_some()
                });
        if is_setup_assign {
            // Skip §§pop right after the if (Java
            // checkPos++ inside the for body).
            if check_pos + 1 < commands.len()
                && commands[check_pos + 1]
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_some()
            {
                check_pos += 1;
            }
            check_pos += 1;
            continue;
        }

        let mut class_path = path_to_search_variant1.clone();
        class_path.remove(0); // remove _global
        if if_item.on_true.is_empty() {
            // If can have zero offset as the code is
            // larger than the bytes limit.
            if if_item.on_false.is_empty()
                && check_pos + 2 == commands.len()
                && commands[check_pos + 1]
                    .as_any()
                    .downcast_ref::<PopItem>()
                    .is_some()
            {
                // Some compilers erase the runtime
                // definition of an interface, leaving
                // only the package setup and its empty
                // existence guard.
                let interface_name = get_without_global(cond_type.as_ref());
                commands.drain(pos..=(check_pos + 1).min(commands.len() - 1));
                commands.insert(
                    pos.min(commands.len()),
                    Box::new(InterfaceActionItem::new(interface_name, Vec::new())),
                );
                return true;
            }
            let parts_snapshot: Vec<Box<dyn GraphTargetItem>> =
                commands.iter().map(|item| item.clone_box()).collect();
            if check_class_content(
                uninitialized_class_traits,
                &parts_snapshot,
                variables,
                check_pos + 1,
                pos,
                commands.len() - 1,
                commands,
                &class_path,
                script_path,
            ) {
                return true;
            }
            break;
        }
        let on_true_snapshot: Vec<Box<dyn GraphTargetItem>> = if_item
            .on_true
            .iter()
            .map(|item| item.clone_box())
            .collect();
        if check_class_content(
            uninitialized_class_traits,
            &on_true_snapshot,
            variables,
            0,
            pos,
            check_pos,
            commands,
            &class_path,
            script_path,
        ) {
            return true;
        }
        break;
    }

    check_variant2(
        uninitialized_class_traits,
        commands,
        variables,
        pos,
        script_path,
    )
}

/// Variant 2 guard shape (Java labeled block):
///
/// ```text
/// if(!a.b.c.D)
/// {
///    if(!a) { _global.a = new Object(); }
///    if(!a.b) { _global.a.b = new Object(); }
///    if(!a.b.c) { _global.a.b.c = new Object(); }
///    ..class_content..
/// }
/// ```
fn check_variant2(
    uninitialized_class_traits: &UninitializedClassTraits,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    variables: &HashMap<String, Box<dyn GraphTargetItem>>,
    pos: usize,
    script_path: &str,
) -> bool {
    let Some(if_item) = commands
        .get(pos)
        .and_then(|item| item.as_any().downcast_ref::<IfItem>())
        .cloned()
    else {
        return false;
    };
    let Some(not_item) = if_item
        .expression
        .as_any()
        .downcast_ref::<NotItem>()
        .cloned()
    else {
        return false;
    };
    let cond_value = not_item.get_not_coerced_value();
    let Some(mem_path) = get_members_path(cond_value.as_ref()) else {
        return false;
    };
    if if_item.on_true.len() < mem_path.len() {
        return false;
    }
    let mut variant2_current_path: Vec<String> = Vec::new();
    let parts: Vec<Box<dyn GraphTargetItem>> = if_item
        .on_true
        .iter()
        .map(|item| item.clone_box())
        .collect();
    let mut check_pos = 0usize;
    while check_pos + 1 < mem_path.len() {
        variant2_current_path.push(mem_path[check_pos].clone());
        let Some(inner_if) = parts[check_pos].as_any().downcast_ref::<IfItem>().cloned() else {
            return false;
        };
        if let Some(inner_not) = inner_if.expression.as_any().downcast_ref::<NotItem>() {
            let inner_value = inner_not.get_not_coerced_value();
            let if2_path = get_members_path(inner_value.as_ref());
            if if2_path.as_deref() != Some(variant2_current_path.as_slice()) {
                return false;
            }
        }
        check_pos += 1;
    }
    check_class_content(
        uninitialized_class_traits,
        &parts,
        variables,
        check_pos,
        pos,
        pos,
        commands,
        &mem_path,
        script_path,
    )
}

/// The condition value of a `NotItem` (Java `nti.value`).
trait NotItemValue {
    fn get_not_coerced_value(&self) -> Box<dyn GraphTargetItem>;
}

impl NotItemValue for NotItem {
    fn get_not_coerced_value(&self) -> Box<dyn GraphTargetItem> {
        self.get_value()
            .map_or_else(|| self.clone_box(), |value| value.clone_box())
    }
}
