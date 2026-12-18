// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pop resolution and temporary handling of `Graph` (split
//! of `Graph.java`): `resolvePopsAfterExitIfs` family,
//! `removeUnreadSetTemporaries`, `promoteUnpoppedPushItems`,
//! and `handleSetTemporaryDeclarations`.
//!
//! Java mutates live `PopItem.resolvedValue` fields; here
//! pops are matched by their unique `order` and resolved
//! via a targeted mutable walk (blocks, if expressions,
//! binary/unary operands, base values).

use std::collections::{HashMap, HashSet};

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::and_item::AndItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::or_item::OrItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

impl Graph {
    /// Whether pop resolution applies (Java
    /// `canResolvePopsAfterExitIfs` hook; base false).
    #[must_use]
    pub fn base_can_resolve_pops_after_exit_ifs(&self) -> bool {
        false
    }

    /// Resolves pops after exit-ifs (Java
    /// `resolvePopsAfterExitIfs`).
    #[allow(clippy::expect_used, reason = "push indices verified above")]
    pub fn resolve_pops_after_exit_ifs(list: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref()) {
                if let Some(subs) = block_subs_mut(&mut list[i]) {
                    for sub in subs {
                        Self::resolve_pops_after_exit_ifs(sub);
                    }
                }
                i += 1;
                continue;
            }
            if list[i].as_any().downcast_ref::<PushItem>().is_some() {
                i += 1;
                continue;
            }
            let pop_orders = Self::unresolved_pop_orders(list[i].as_ref());
            if pop_orders.is_empty() {
                i += 1;
                continue;
            }
            let mut push_indices: Vec<usize> = Vec::new();
            let mut start = i;
            while start > 0 {
                start -= 1;
                let prev = &list[start];
                if prev.as_any().downcast_ref::<PushItem>().is_some() {
                    push_indices.insert(0, start);
                    if push_indices.len() == pop_orders.len() {
                        break;
                    }
                } else if prev.as_any().downcast_ref::<SetTemporaryItem>().is_none()
                    && !Self::is_exit_if(prev.as_ref())
                {
                    break;
                }
            }
            if push_indices.len() != pop_orders.len()
                || !Self::can_move_pushed_values(list, &push_indices, i)
            {
                i += 1;
                continue;
            }
            let mut sorted_orders = pop_orders.clone();
            sorted_orders.sort_unstable();
            let mut assignments: HashMap<i64, Box<dyn GraphTargetItem>> = HashMap::new();
            for (p, order) in sorted_orders.iter().enumerate() {
                let push_index = push_indices[push_indices.len() - 1 - p];
                let value = list[push_index]
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .expect("checked")
                    .value()
                    .map(super::super::graph_target_item::GraphTargetItem::clone_box);
                if let Some(value) = value {
                    assignments.insert(*order, value);
                }
            }
            set_pop_resolved(&mut list[i], &assignments);
            for &push_index in push_indices.iter().rev() {
                list.remove(push_index);
            }
            // Java: i -= pushIndices.size(); loop i++ — net:
            // stay at the (shifted) current item index.
            i += 1;
        }
    }

    /// Orders of unresolved pops in an item (Java
    /// `getUnresolvedPops`, identity-deduped by `order`).
    #[must_use]
    pub fn unresolved_pop_orders(item: &dyn GraphTargetItem) -> Vec<i64> {
        if let Some(pop) = item.as_any().downcast_ref::<PopItem>() {
            return vec![pop.order];
        }
        let mut orders: Vec<i64> = Vec::new();
        let mut seen: HashSet<i64> = HashSet::new();
        let mut collect = |candidate: &dyn GraphTargetItem| {
            if let Some(pop) = candidate.as_any().downcast_ref::<PopItem>()
                && pop.resolved_value.is_none()
                && seen.insert(pop.order)
            {
                orders.push(pop.order);
            }
        };
        collect(item);
        for sub in item.get_all_sub_items_recursively() {
            collect(sub.as_ref());
        }
        orders
    }

    /// Whether the item is an exit-if (Java `isExitIf`).
    #[allow(clippy::expect_used, reason = "branch checked non-empty above")]
    pub fn is_exit_if(item: &dyn GraphTargetItem) -> bool {
        let Some(ifi) = item.as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        if ifi.expression.has_side_effect() {
            return false;
        }
        let exit_branch: Option<&Vec<Box<dyn GraphTargetItem>>> = if ifi.on_false.is_empty() {
            Some(&ifi.on_true)
        } else if ifi.on_true.is_empty() {
            Some(&ifi.on_false)
        } else {
            None
        };
        exit_branch.is_some_and(|branch| {
            !branch.is_empty()
                && crate::graph::model::exit_item::is_exit_item(
                    branch.last().expect("checked").as_ref(),
                )
        })
    }

    /// Whether pushed values can move to the pops (Java
    /// `canMovePushedValues`).
    #[must_use]
    pub fn can_move_pushed_values(
        list: &[Box<dyn GraphTargetItem>],
        push_indices: &[usize],
        command_index: usize,
    ) -> bool {
        for &push_index in push_indices {
            let Some(value) = list[push_index]
                .as_any()
                .downcast_ref::<PushItem>()
                .and_then(|push| push.value())
            else {
                return false;
            };
            if value.has_side_effect() {
                return false;
            }
            let mut read_temps: HashSet<i32> = HashSet::new();
            if let Some(temp) = temp_index_of(value) {
                read_temps.insert(temp);
            }
            for sub in value.get_all_sub_items_recursively() {
                if let Some(temp) = temp_index_of(sub.as_ref()) {
                    read_temps.insert(temp);
                }
            }
            for between in &list[push_index + 1..command_index] {
                if let Some(st) = between.as_any().downcast_ref::<SetTemporaryItem>()
                    && read_temps.contains(&st.temp_index)
                {
                    return false;
                }
            }
        }
        true
    }

    /// Removes side-effect-free unread set-temporaries
    /// (Java `removeUnreadSetTemporaries`).
    pub fn remove_unread_set_temporaries(&mut self, list: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut read: HashSet<i32> = HashSet::new();
        for item in list.iter() {
            self.collect_temp_reads(item.as_ref(), &mut read);
        }
        Self::remove_unread_set_temporaries_with_read(list, &read);
    }

    fn remove_unread_set_temporaries_with_read(
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        read: &HashSet<i32>,
    ) {
        let mut index = i32::try_from(list.len()).unwrap_or(i32::MAX) - 1;
        while index >= 0 {
            let i = usize::try_from(index).unwrap_or(0);
            let mut removed = false;
            if let Some(st) = list[i].as_any().downcast_ref::<SetTemporaryItem>()
                && !read.contains(&st.temp_index)
                && st
                    .base()
                    .value
                    .as_ref()
                    .is_some_and(|value| !value.has_side_effect())
            {
                // Java Graph.removeUnreadSetTemporaries:1744 checks
                // the read set first and short-circuits; evaluating
                // has_side_effect for every temp unconditionally is
                // exponential over dup-shared subtrees (FLEX-250).
                list.remove(i);
                removed = true;
            }
            if !removed
                && is_block_item(list[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[i])
            {
                for sub in subs {
                    Self::remove_unread_set_temporaries_with_read(sub, read);
                }
            }
            index -= 1;
        }
    }

    /// Marks unpopped pushes as comments (Java
    /// `promoteUnpoppedPushItemsToCommands`).
    pub fn promote_unpopped_push_items_to_commands(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        if self.has_shared_operand_stack() || Self::contains_pop_items(list) {
            return;
        }
        for item in list.iter_mut() {
            mark_unpopped_pushes(item);
        }
    }
}

/// Whether the list contains unresolved pops anywhere
/// (Java `containsPopItems`).
fn mark_unpopped_pushes(item: &mut Box<dyn GraphTargetItem>) {
    if let Some(push) = item.as_any_mut().downcast_mut::<PushItem>() {
        push.as_comment = true;
        push.comment = Some("unpopped".to_string());
    }
    if let Some(ifi) = item.as_any_mut().downcast_mut::<IfItem>() {
        mark_unpopped_pushes(&mut ifi.expression);
        for child in &mut ifi.on_true {
            mark_unpopped_pushes(child);
        }
        for child in &mut ifi.on_false {
            mark_unpopped_pushes(child);
        }
        return;
    }
    if is_block_item(item.as_ref())
        && let Some(subs) = block_subs_mut(item)
    {
        for sub in subs {
            for child in sub {
                mark_unpopped_pushes(child);
            }
        }
        return;
    }
    if let Some(rc) = item.base_mut().value.take() {
        let mut boxed = rc.clone_box();
        mark_unpopped_pushes(&mut boxed);
        item.base_mut().value = Some(std::rc::Rc::from(boxed));
    }
}

/// Sets resolved values on pops by order (targeted mutable
/// walk: blocks, if expressions/branches, binary operands,
/// base values).
fn set_pop_resolved(
    item: &mut Box<dyn GraphTargetItem>,
    assignments: &HashMap<i64, Box<dyn GraphTargetItem>>,
) {
    if assignments.is_empty() {
        return;
    }
    if let Some(pop) = item.as_any_mut().downcast_mut::<PopItem>() {
        if let Some(value) = assignments.get(&pop.order) {
            pop.resolved_value = Some(value.clone_box());
        }
        return;
    }
    if let Some(ifi) = item.as_any_mut().downcast_mut::<IfItem>() {
        set_pop_resolved(&mut ifi.expression, assignments);
        for child in &mut ifi.on_true {
            set_pop_resolved(child, assignments);
        }
        for child in &mut ifi.on_false {
            set_pop_resolved(child, assignments);
        }
        return;
    }
    if is_block_item(item.as_ref()) {
        if let Some(subs) = block_subs_mut(item) {
            for sub in subs {
                for child in sub {
                    set_pop_resolved(child, assignments);
                }
            }
        }
        return;
    }
    // Binary operands (concrete binary item types).
    if let Some(bin) = item.as_any_mut().downcast_mut::<BinaryOpItemBase>() {
        set_pop_resolved(&mut bin.left_side, assignments);
        set_pop_resolved(&mut bin.right_side, assignments);
        return;
    }
    if let Some(and) = item.as_any_mut().downcast_mut::<AndItem>() {
        let bin = and.binary_base_mut();
        set_pop_resolved(&mut bin.left_side, assignments);
        set_pop_resolved(&mut bin.right_side, assignments);
        return;
    }
    if let Some(or) = item.as_any_mut().downcast_mut::<OrItem>() {
        let bin = or.binary_base_mut();
        set_pop_resolved(&mut bin.left_side, assignments);
        set_pop_resolved(&mut bin.right_side, assignments);
        return;
    }
    if let Some(rc) = item.base_mut().value.take() {
        let mut boxed = rc.clone_box();
        set_pop_resolved(&mut boxed, assignments);
        item.base_mut().value = Some(std::rc::Rc::from(boxed));
    }
}
