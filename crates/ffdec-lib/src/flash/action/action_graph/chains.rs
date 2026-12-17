// SPDX-License-Identifier: LGPL-3.0-or-later
//! Duplicated-comparison chain resolution (split
//! from `final_process` for the layout gate).

use std::collections::HashSet;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

use super::super::model::enumerated_value_action_item::EnumeratedValueActionItem;
use super::super::model::function_action_item::FunctionActionItem;
use super::super::model::operations::{EqActionItem, NeqActionItem};

type ItemList = Vec<Box<dyn GraphTargetItem>>;

fn is_cached_temporary(item: &dyn GraphTargetItem, index: i32) -> bool {
    temp_index_of(item) == Some(index) && item.as_any().downcast_ref::<SetTemporaryItem>().is_none()
}

fn leaves_preserved_stack_alone(
    commands: &[Box<dyn GraphTargetItem>],
    preserved_temp: i32,
) -> bool {
    fn walk(item: &dyn GraphTargetItem, preserved_temp: i32, seen: &mut Vec<usize>) -> bool {
        let addr = std::ptr::from_ref(item).cast::<()>() as usize;
        if seen.contains(&addr) {
            return false;
        }
        seen.push(addr);
        if item.as_any().downcast_ref::<FunctionActionItem>().is_some() {
            return false;
        }
        let any = item.as_any();
        let invalid = any.downcast_ref::<PushItem>().is_some()
            || (any
                .downcast_ref::<PopItem>()
                .is_some_and(|pop| pop.resolved_value.is_none()))
            || any
                .downcast_ref::<super::super::model::enumerate_action_item::EnumerateActionItem>()
                .is_some()
            || any.downcast_ref::<EnumeratedValueActionItem>().is_some()
            || any.downcast_ref::<GotoItem>().is_some()
            || any.downcast_ref::<LabelItem>().is_some()
            || any.downcast_ref::<BreakItem>().is_some()
            || any.downcast_ref::<ContinueItem>().is_some()
            || (any
                .downcast_ref::<SetTemporaryItem>()
                .is_some_and(|st| st.temp_index == preserved_temp));
        if invalid {
            return false;
        }
        if temp_index_of(item).is_none() || any.downcast_ref::<SetTemporaryItem>().is_some() {
            for child in item.get_all_sub_items() {
                if !walk(child.as_ref(), preserved_temp, seen) {
                    // Java returns the visitor result for this
                    // item; a false child result only stops
                    // descent, validity is unchanged unless an
                    // invalid type was flagged. The port
                    // treats child-false as validity-false
                    // when the child itself was invalid,
                    // matching the outer checks here.
                    return false;
                }
            }
        }
        true
    }
    let mut seen: Vec<usize> = Vec::new();
    commands
        .iter()
        .all(|command| walk(command.as_ref(), preserved_temp, &mut seen))
}

fn is_cached_comparison(item: &IfItem, temp: i32, preserved_temp: i32) -> bool {
    let any = item.expression.as_any();
    if any.downcast_ref::<EqActionItem>().is_none() && any.downcast_ref::<NeqActionItem>().is_none()
    {
        return false;
    }
    let (left, right) = comparison_sides(item.expression.as_ref());
    let other = if is_cached_temporary(left.as_ref(), temp) {
        right
    } else if is_cached_temporary(right.as_ref(), temp) {
        left
    } else {
        return false;
    };
    leaves_preserved_stack_alone(std::slice::from_ref(&other), preserved_temp)
}

fn comparison_sides(
    item: &dyn GraphTargetItem,
) -> (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>) {
    if let Some(eq) = item.as_any().downcast_ref::<EqActionItem>() {
        let base = eq.binary_base();
        return (base.left_side.clone_box(), base.right_side.clone_box());
    }
    if let Some(neq) = item.as_any().downcast_ref::<NeqActionItem>() {
        let base = neq.binary_base();
        return (base.left_side.clone_box(), base.right_side.clone_box());
    }
    (item.clone_box(), item.clone_box())
}

fn is_restored_comparison(commands: &[Box<dyn GraphTargetItem>]) -> bool {
    commands.len() == 3
        && commands[0]
            .as_any()
            .downcast_ref::<SetTemporaryItem>()
            .is_some()
        && commands[1].as_any().downcast_ref::<PushItem>().is_some()
        && commands[2].as_any().downcast_ref::<IfItem>().is_some()
}

/// One restore level path (true = taken onTrue side).
#[derive(Clone, Copy)]
struct RestorePath {
    on_true: bool,
}

pub(super) fn resolve_duplicated_comparison_chains(list: &mut ItemList) {
    let mut i = 1usize;
    while i + 2 < list.len() {
        if !resolve_chain_at(list, i) {
            i += 1;
        }
    }
}

#[allow(
    unused_assignments,
    reason = "Java valid flag overwritten per branch before read"
)]
#[allow(
    clippy::too_many_lines,
    reason = "Java resolveDuplicatedComparisonChains walk ported as written"
)]
fn resolve_chain_at(list: &mut ItemList, i: usize) -> bool {
    let Some(snapshot) = list[i - 1].as_any().downcast_ref::<SetTemporaryItem>() else {
        return false;
    };
    if snapshot.temp_index <= 0 {
        return false;
    }
    let Some(push) = list[i].as_any().downcast_ref::<PushItem>() else {
        return false;
    };
    let Some(push_value) = push.value() else {
        return false;
    };
    if !is_cached_temporary(push_value, snapshot.temp_index) {
        return false;
    }
    let Some(first_if) = list[i + 1].as_any().downcast_ref::<IfItem>() else {
        return false;
    };
    let Some(after_pop) = list[i + 2].as_any().downcast_ref::<PopItem>() else {
        return false;
    };
    if after_pop.resolved_value.is_some() {
        return false;
    }
    let snapshot_temp = snapshot.temp_index;
    let snapshot_value = snapshot
        .value()
        .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    let snapshot_src = snapshot.base().src.clone();
    let snapshot_line = snapshot.base().line_start_item.clone();
    let mut aliases: HashSet<i32> = HashSet::from([snapshot_temp]);
    let mut paths: Vec<RestorePath> = Vec::new();
    let mut current_temp = snapshot_temp;
    let mut valid = true;
    // Walk the chain through owned clones (read-only).
    let mut current_if: Option<IfItem> = Some(first_if.clone());
    loop {
        let Some(current) = &current_if else {
            valid = false;
            break;
        };
        if !is_cached_comparison(current, current_temp, snapshot_temp) {
            valid = false;
            break;
        }
        let restore_true = is_restored_comparison(&current.on_true);
        let restore_false = is_restored_comparison(&current.on_false);
        if restore_true == restore_false {
            valid = !restore_true
                && leaves_preserved_stack_alone(&current.on_true, snapshot_temp)
                && leaves_preserved_stack_alone(&current.on_false, snapshot_temp);
            break;
        }
        let on_true_side = restore_true;
        let unmatched = if on_true_side {
            &current.on_true
        } else {
            &current.on_false
        };
        let matched = if on_true_side {
            &current.on_false
        } else {
            &current.on_true
        };
        if !leaves_preserved_stack_alone(matched, snapshot_temp) {
            valid = false;
            break;
        }
        let Some(restore) = unmatched[0].as_any().downcast_ref::<SetTemporaryItem>() else {
            valid = false;
            break;
        };
        let Some(restore_pop) = restore
            .value()
            .and_then(|v| v.as_any().downcast_ref::<PopItem>())
        else {
            valid = false;
            break;
        };
        if restore_pop.resolved_value.is_some()
            || restore.temp_index <= 0
            || !aliases.insert(restore.temp_index)
            || !is_cached_temporary(
                unmatched[1]
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|p| p.value())
                    .unwrap_or(unmatched[1].as_ref()),
                restore.temp_index,
            )
        {
            valid = false;
            break;
        }
        paths.push(RestorePath {
            on_true: on_true_side,
        });
        current_temp = restore.temp_index;
        current_if = unmatched[2].as_any().downcast_ref::<IfItem>().cloned();
    }
    if !valid || paths.is_empty() {
        return false;
    }
    apply_chain_restores(
        list,
        i,
        &paths,
        snapshot_temp,
        snapshot_value.as_deref(),
        snapshot_src.as_ref(),
        snapshot_line.as_ref(),
    );
    list.remove(i + 2);
    list.remove(i);
    true
}

fn apply_chain_restores(
    list: &mut ItemList,
    i: usize,
    paths: &[RestorePath],
    snapshot_temp: i32,
    snapshot_value: Option<&dyn GraphTargetItem>,
    snapshot_src: Option<&std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
    snapshot_line: Option<&std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
) {
    let Some(root) = list[i + 1].as_any_mut().downcast_mut::<IfItem>() else {
        return;
    };
    apply_restore_level(
        root,
        0,
        paths,
        snapshot_temp,
        snapshot_value,
        snapshot_src,
        snapshot_line,
    );
}

#[allow(clippy::too_many_arguments, reason = "Java restore-walk state bundle")]
fn apply_restore_level(
    current: &mut IfItem,
    level: usize,
    paths: &[RestorePath],
    snapshot_temp: i32,
    snapshot_value: Option<&dyn GraphTargetItem>,
    snapshot_src: Option<&std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
    snapshot_line: Option<&std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
) {
    let Some(path) = paths.get(level) else {
        return;
    };
    let unmatched: &mut Vec<Box<dyn GraphTargetItem>> = if path.on_true {
        &mut current.on_true
    } else {
        &mut current.on_false
    };
    let Some(alias_temp) = unmatched[0]
        .as_any()
        .downcast_ref::<SetTemporaryItem>()
        .map(|st| st.temp_index)
    else {
        return;
    };
    let cached: Box<dyn GraphTargetItem> = Box::new(TemporaryItem::new(
        Some(
            crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect::instance(),
        ),
        snapshot_src.cloned(),
        snapshot_line.cloned(),
        snapshot_value.map_or_else(
            || Box::new(PopItem::fresh_for_stack()) as Box<dyn GraphTargetItem>,
            |value| value.clone_box(),
        ),
        snapshot_temp,
    ));
    if let Some(pop) = unmatched[0]
        .as_any_mut()
        .downcast_mut::<SetTemporaryItem>()
        .and_then(|st| st.base_mut().value.as_mut())
        .and_then(|value| value.as_any_mut().downcast_mut::<PopItem>())
    {
        pop.resolved_value = Some(cached.clone_box());
    }
    {
        let Some(next_if) = unmatched[2].as_any_mut().downcast_mut::<IfItem>() else {
            return;
        };
        assign_cached_side(next_if, alias_temp, cached.as_ref());
    }
    unmatched.remove(1);
    if level + 1 < paths.len() {
        let Some(next_if) = unmatched[1].as_any_mut().downcast_mut::<IfItem>() else {
            return;
        };
        apply_restore_level(
            next_if,
            level + 1,
            paths,
            snapshot_temp,
            snapshot_value,
            snapshot_src,
            snapshot_line,
        );
    }
}

fn assign_cached_side(if_item: &mut IfItem, alias_temp: i32, cached: &dyn GraphTargetItem) {
    let any = if_item.expression.as_any_mut();
    if let Some(eq) = any.downcast_mut::<EqActionItem>() {
        let base = eq.binary_base_mut();
        if is_cached_temporary(base.left_side.as_ref(), alias_temp) {
            base.left_side = cached.clone_box();
        } else {
            base.right_side = cached.clone_box();
        }
    } else if let Some(neq) = any.downcast_mut::<NeqActionItem>() {
        let base = neq.binary_base_mut();
        if is_cached_temporary(base.left_side.as_ref(), alias_temp) {
            base.left_side = cached.clone_box();
        } else {
            base.right_side = cached.clone_box();
        }
    }
}
