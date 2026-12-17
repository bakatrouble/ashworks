// SPDX-License-Identifier: LGPL-3.0-or-later
//! Conditional merging of `Graph` (split of `Graph.java`):
//! `mergeDuplicatedConditionals`, plus the temp-read
//! collection helpers (`collectTempReads`,
//! `getPrintedChildren` base hook) shared with the
//! set-temporary passes.
//!
//! Java identity comparisons on `getThroughDuplicate()`
//! results become type + temp-index + value equality here
//! (boxes are cloned where Java aliases — documented
//! crate-wide idiom). The temp-read visited set is dropped:
//! cloned trees are finite, so re-walking shared-shaped
//! subtrees only re-adds the same indices.

use std::collections::HashSet;

use crate::graph::block::is_block_item;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

impl Graph {
    /// Printed children hook (Java `getPrintedChildren`;
    /// base null = use visited children).
    pub fn base_get_printed_children(
        &self,
        _item: &dyn GraphTargetItem,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        None
    }

    /// Collects indices of temporaries read by `item`
    /// (Java `collectTempReads`, minus the identity visited
    /// set — see module doc).
    pub fn collect_temp_reads(&self, item: &dyn GraphTargetItem, read: &mut HashSet<i32>) {
        if item.as_any().downcast_ref::<SetTemporaryItem>().is_none()
            && let Some(temp_index) = temp_index_of(item)
        {
            read.insert(temp_index);
        }
        if let Some(printed) = self.get_printed_children(item) {
            for child in &printed {
                self.collect_temp_reads(child.as_ref(), read);
            }
            return;
        }
        for child in item.get_all_sub_items() {
            self.collect_temp_reads(child.as_ref(), read);
        }
    }

    /// `collectTempReads` with an exclusion predicate for
    /// pattern items (see `merge_one_conditional`).
    pub fn collect_temp_reads_filtered(
        &self,
        item: &dyn GraphTargetItem,
        read: &mut HashSet<i32>,
        skip: &dyn Fn(&dyn GraphTargetItem) -> bool,
    ) {
        if skip(item) {
            return;
        }
        if item.as_any().downcast_ref::<SetTemporaryItem>().is_none()
            && let Some(temp_index) = temp_index_of(item)
        {
            read.insert(temp_index);
        }
        if let Some(printed) = self.get_printed_children(item) {
            for child in &printed {
                self.collect_temp_reads_filtered(child.as_ref(), read, skip);
            }
            return;
        }
        for child in item.get_all_sub_items() {
            self.collect_temp_reads_filtered(child.as_ref(), read, skip);
        }
    }

    /// Merges duplicated conditionals (Java
    /// `mergeDuplicatedConditionals`).
    #[allow(
        clippy::too_many_lines,
        reason = "Java mergeDuplicatedConditionals kept sequential"
    )]
    #[allow(
        clippy::needless_range_loop,
        reason = "index-based pattern scan with removals"
    )]
    pub fn merge_duplicated_conditionals(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        root: &Vec<Box<dyn GraphTargetItem>>,
    ) {
        for idx in 0..list.len() {
            if is_block_item(list[idx].as_ref()) {
                let root_snapshot: Vec<Box<dyn GraphTargetItem>> =
                    root.iter().map(|item| item.clone_box()).collect();
                if let Some(subs) = crate::graph::block::block_subs_mut(&mut list[idx]) {
                    for sub in subs {
                        self.merge_duplicated_conditionals(sub, &root_snapshot);
                    }
                }
            }
        }
        let mut i = 0;
        while i + 3 < list.len() {
            if !self.merge_one_conditional(list, root, i) {
                i += 1;
                continue;
            }
            if list
                .get(i)
                .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
                .is_none()
            {
                // Java: saved temp removed (i-- in Java loop).
                continue;
            }
            i += 1;
        }
    }

    /// One merge attempt at `list[i..i+3]`; returns true
    /// when the pattern matched (Java continues scanning
    /// at the same i after removals).
    #[allow(
        clippy::expect_used,
        clippy::too_many_lines,
        reason = "Java merge pattern kept sequential"
    )]
    fn merge_one_conditional(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        root: &[Box<dyn GraphTargetItem>],
        i: usize,
    ) -> bool {
        let Some(saved) = list[i].as_any().downcast_ref::<SetTemporaryItem>().cloned() else {
            return false;
        };
        let Some(pushed) = list[i + 1]
            .as_any()
            .downcast_ref::<PushItem>()
            .and_then(|push| push.value())
            .and_then(|value| {
                value
                    .as_any()
                    .downcast_ref::<DuplicateSourceItem>()
                    .cloned()
            })
        else {
            return false;
        };
        let (first, second) = {
            let Some(first) = list[i + 2].as_any().downcast_ref::<IfItem>().cloned() else {
                return false;
            };
            let Some(second) = list[i + 3].as_any().downcast_ref::<IfItem>().cloned() else {
                return false;
            };
            (first, second)
        };
        // Unwrap negations.
        let mut first_condition = first.expression.clone_box();
        let mut first_negated = false;
        while first_condition.as_any().downcast_ref::<NotItem>().is_some() {
            first_condition = match first_condition.base().value.as_ref().map(|v| v.clone_box()) {
                Some(value) => value,
                None => return false,
            };
            first_negated = !first_negated;
        }
        let mut second_condition = second.expression.clone_box();
        let mut second_negated = false;
        while second_condition
            .as_any()
            .downcast_ref::<NotItem>()
            .is_some()
        {
            second_condition = match second_condition
                .base()
                .value
                .as_ref()
                .map(|v| v.clone_box())
            {
                Some(value) => value,
                None => return false,
            };
            second_negated = !second_negated;
        }
        let Some(duplicate) = first_condition
            .as_any()
            .downcast_ref::<DuplicateItem>()
            .cloned()
        else {
            return false;
        };
        let second_is_unresolved_pop = second_condition
            .as_any()
            .downcast_ref::<PopItem>()
            .is_some_and(|pop| pop.resolved_value.is_none());
        if !second_is_unresolved_pop
            || first_negated == second_negated
            || !first.on_false.is_empty()
            || !second.on_false.is_empty()
            || Self::contains_pop_items(&first.on_true)
        {
            return false;
        }
        let Some(saved_value) = saved.base().value.as_ref().map(|v| v.clone_box()) else {
            return false;
        };
        if saved.temp_index != pushed.temp_index
            || saved.temp_index != duplicate.temp_index
            || !same_through_duplicate(saved_value.as_ref(), &pushed)
            || !same_through_duplicate(saved_value.as_ref(), &duplicate)
        {
            return false;
        }
        let mut pushes_value = false;
        for command in &first.on_true {
            pushes_value |= command.as_any().downcast_ref::<PushItem>().is_some();
            pushes_value |= command
                .get_all_sub_items_recursively()
                .iter()
                .any(|sub| sub.as_any().downcast_ref::<PushItem>().is_some());
        }
        if pushes_value {
            return false;
        }

        let original_condition = first.expression.clone_box();
        let new_expression = if first_negated {
            saved_value.clone_box().invert(first.expression.get_src())
        } else {
            saved_value.clone_box()
        };
        {
            let ifi = list[i + 2]
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .expect("checked");
            ifi.expression = new_expression;
            ifi.on_false = second.on_true.iter().map(|item| item.clone_box()).collect();
            ifi.on_false_part.clone_from(&second.on_true_part);
        }
        list.remove(i + 3);
        list.remove(i + 1);

        let mut read_temps: HashSet<i32> = HashSet::new();
        for item in list.iter() {
            self.collect_temp_reads(item.as_ref(), &mut read_temps);
        }
        // Root snapshot predates the removals above; skip the
        // matched pattern items (push source / duplicate)
        // whose reads Java would no longer see.
        let saved_temp = saved.temp_index;
        for item in root {
            self.collect_temp_reads_filtered(item.as_ref(), &mut read_temps, &|candidate| {
                let is_pattern_temp_item = temp_index_of(candidate) == Some(saved_temp)
                    && (candidate
                        .as_any()
                        .downcast_ref::<DuplicateSourceItem>()
                        .is_some()
                        || candidate.as_any().downcast_ref::<DuplicateItem>().is_some());
                is_pattern_temp_item && same_through_duplicate(candidate, saved_value.as_ref())
            });
        }
        if read_temps.contains(&saved.temp_index) {
            let ifi = list[i + 2]
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .expect("checked");
            ifi.expression = original_condition;
        } else {
            list.remove(i);
        }
        true
    }
}

/// Java `getThroughDuplicate() ==` identity, approximated by
/// value equality on the cloned results.
fn same_through_duplicate(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    let a_through = a.get_through_duplicate();
    let b_through = b.get_through_duplicate();
    a_through.as_ref().item_equals(b_through.as_ref())
        || (a_through.as_any().type_id() == b_through.as_any().type_id()
            && temp_index_of(a_through.as_ref()) == temp_index_of(b_through.as_ref()))
}
