// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flat double-negation guard shapes of
//! `ActionScript2ClassDetectorCrippled.checkIfVariants`
//! (Java: the stripped variants where the
//! `ActionIncorrectClassHeaderRemover`-processed
//! header leaves `!!path` statements in the flat
//! command list).
//!
//! Documented deviations: out-of-range guard reads
//! stop the variant scan instead of Java's
//! `IndexOutOfBoundsException` (see the module doc).

use std::collections::HashMap;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::as2::class_detector::path::{
    expand_ternars, get_members_path, is_member_of_path,
};
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;

use super::content::check_class_content;

/// Cloned parts without a trailing `§§pop` (Java
/// `parts` construction in both variants).
fn parts_without_trailing_pop(
    commands: &[Box<dyn GraphTargetItem>],
) -> Vec<Box<dyn GraphTargetItem>> {
    let mut parts: Vec<Box<dyn GraphTargetItem>> =
        commands.iter().map(|item| item.clone_box()).collect();
    if parts
        .last()
        .is_some_and(|item| item.as_any().downcast_ref::<PopItem>().is_some())
    {
        parts.pop();
    }
    parts
}

/// Inner value of a double-negation item (`!!x` ->
/// `x`); `None` when the shape does not match.
fn double_not_value(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
    let outer = item.as_any().downcast_ref::<NotItem>()?;
    let inner = outer.get_original()?.as_any().downcast_ref::<NotItem>()?;
    inner.get_original().map(GraphTargetItem::clone_box)
}

/// Checks the crippled variants at `pos` (Java
/// `checkIfVariants`).
#[allow(clippy::too_many_arguments, reason = "mirrors the Java signature")]
pub(super) fn check_if_variants(
    uninitialized_class_traits: &UninitializedClassTraits,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    variables: &HashMap<String, Box<dyn GraphTargetItem>>,
    pos: usize,
    script_path: &str,
) -> bool {
    expand_ternars(commands);

    // Variant 1 (stripped):
    //   !!_global.a
    //   _global.a = new Object();
    //   §§pop();
    //   !!_global.a.b.D
    //   ..class_content..
    let mut path_to_search: Vec<String> = vec!["_global".to_string()];
    let mut check_pos = pos;
    while check_pos < commands.len() {
        let Some(cond_type) = commands
            .get(check_pos)
            .and_then(|item| double_not_value(item.as_ref()))
        else {
            break;
        };
        let mut new_member_name = String::new();
        if !is_member_of_path(cond_type.as_ref(), &path_to_search, &mut new_member_name) {
            break;
        }
        path_to_search.push(new_member_name);
        if check_pos + 1 >= commands.len() {
            break;
        }
        check_pos += 1;
        let next_is_new_object = commands.get(check_pos).is_some_and(|item| {
            item.as_any()
                .downcast_ref::<SetMemberActionItem>()
                .is_some_and(|sm| {
                    sm.value()
                        .as_any()
                        .downcast_ref::<NewObjectActionItem>()
                        .is_some()
                })
        });
        if next_is_new_object {
            // Skip §§pop right after, if present.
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
        let mut class_path = path_to_search.clone();
        if !class_path.is_empty() {
            class_path.remove(0);
        }
        let parts = parts_without_trailing_pop(commands);
        if check_class_content(
            uninitialized_class_traits,
            &parts,
            variables,
            check_pos,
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

    check_variant2(
        uninitialized_class_traits,
        commands,
        variables,
        pos,
        script_path,
    )
}

/// Variant 2 (stripped):
///   !!a.b.c.D
#[allow(clippy::too_many_arguments, reason = "mirrors the Java signature")]
fn check_variant2(
    uninitialized_class_traits: &UninitializedClassTraits,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    variables: &HashMap<String, Box<dyn GraphTargetItem>>,
    pos: usize,
    script_path: &str,
) -> bool {
    //   !!a.b.c.D
    //   !!a
    //   _global.a = new Object();
    //   !!a.b
    //   _global.a.b = new Object();
    //   !!a.b.c
    //   _global.a.b.c = new Object();
    //   ..class_content..
    let variant2 = commands
        .get(pos)
        .and_then(|item| double_not_value(item.as_ref()))
        .and_then(|value| get_members_path(value.as_ref()));
    if let Some(mem_path) = variant2 {
        let mut current_path: Vec<String> = Vec::new();
        let mut check_pos = 0usize;
        let mut failed = false;
        while check_pos + 1 < mem_path.len() {
            current_path.push(mem_path[check_pos].clone());
            let real_pos = pos + 1 + check_pos * 2;
            let Some(if2_path) = commands
                .get(real_pos)
                .and_then(|item| double_not_value(item.as_ref()))
                .and_then(|value| get_members_path(value.as_ref()))
            else {
                failed = true;
                break;
            };
            if if2_path != current_path {
                failed = true;
                break;
            }
            check_pos += 1;
        }
        if !failed {
            let parts = parts_without_trailing_pop(commands);
            if check_class_content(
                uninitialized_class_traits,
                &parts,
                variables,
                pos + 1 + check_pos * 2,
                pos,
                commands.len() - 1,
                commands,
                &mem_path,
                script_path,
            ) {
                return true;
            }
        }
    }

    false
}
