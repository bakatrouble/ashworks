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
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

/// Exclusion predicate for `collect_temp_reads_filtered`.
type SkipPredicate<'a> = &'a dyn Fn(&dyn GraphTargetItem) -> bool;

/// Reference-walking temp-read collector (Java
/// `collectTempReads` over shared items).
struct TempReadWalk<'a> {
    graph: &'a Graph,
    read: &'a mut HashSet<i32>,
    skip: Option<SkipPredicate<'a>>,
}

impl TempReadWalk<'_> {
    fn collect(&mut self, item: &dyn GraphTargetItem) {
        if self.skip.is_some_and(|skip| skip(item)) {
            return;
        }
        if item.as_any().downcast_ref::<SetTemporaryItem>().is_none()
            && let Some(temp_index) = temp_index_of(item)
        {
            self.read.insert(temp_index);
        }
        if let Some(printed) = self.graph.get_printed_children(item) {
            for child in &printed {
                self.collect(child.as_ref());
            }
            return;
        }
        item.visit_children(&mut *self);
    }
}

impl GraphTargetVisitorInterface for TempReadWalk<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem) -> bool {
        self.collect(item);
        true
    }
}

/// Unwraps `NotItem` layers by reference, returning the
/// inner item and negation parity.
fn unwrap_negated(mut condition: &dyn GraphTargetItem) -> Option<(&dyn GraphTargetItem, bool)> {
    let mut negated = false;
    while condition.as_any().downcast_ref::<NotItem>().is_some() {
        let value = condition.base().value.as_ref()?;
        let inner: &dyn GraphTargetItem = value.as_ref();
        condition = inner;
        negated = !negated;
    }
    Some((condition, negated))
}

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
    /// set — see module doc). Walks child references (Java
    /// shares items); the previous `getAllSubItems` port
    /// deep-cloned every descendant at every level.
    pub fn collect_temp_reads(&self, item: &dyn GraphTargetItem, read: &mut HashSet<i32>) {
        let mut walk = TempReadWalk {
            graph: self,
            read,
            skip: None,
        };
        walk.collect(item);
    }

    /// `collectTempReads` with an exclusion predicate for
    /// pattern items (see `merge_one_conditional`).
    pub fn collect_temp_reads_filtered(
        &self,
        item: &dyn GraphTargetItem,
        read: &mut HashSet<i32>,
        skip: &dyn Fn(&dyn GraphTargetItem) -> bool,
    ) {
        let mut walk = TempReadWalk {
            graph: self,
            read,
            skip: Some(skip),
        };
        walk.collect(item);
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
                // Java passes the same `root` reference down
                // (Graph.java:3358); the snapshot is taken once
                // by `translate`. Re-cloning it per block made
                // this O(blocks x whole tree) deep clones.
                if let Some(subs) = crate::graph::block::block_subs_mut(&mut list[idx]) {
                    for sub in subs {
                        self.merge_duplicated_conditionals(sub, root);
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
        // Read phase over references (Java shares the items);
        // cloning both IfItems deep-cloned their branches per
        // candidate (FLEX-252).
        let Some(saved) = list[i].as_any().downcast_ref::<SetTemporaryItem>() else {
            return false;
        };
        let saved_temp = saved.temp_index;
        let Some(pushed) = list[i + 1]
            .as_any()
            .downcast_ref::<PushItem>()
            .and_then(|push| push.value())
            .and_then(|value| value.as_any().downcast_ref::<DuplicateSourceItem>())
        else {
            return false;
        };
        let Some(first) = list[i + 2].as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        let Some(second) = list[i + 3].as_any().downcast_ref::<IfItem>() else {
            return false;
        };
        // Unwrap negations (by reference).
        let Some((first_condition, first_negated)) = unwrap_negated(first.expression.as_ref())
        else {
            return false;
        };
        let Some((second_condition, second_negated)) = unwrap_negated(second.expression.as_ref())
        else {
            return false;
        };
        let Some(duplicate) = first_condition.as_any().downcast_ref::<DuplicateItem>() else {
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
        if saved_temp != pushed.temp_index
            || saved_temp != duplicate.temp_index
            || !same_through_duplicate(saved_value.as_ref(), pushed)
            || !same_through_duplicate(saved_value.as_ref(), duplicate)
        {
            return false;
        }
        let mut pushes_value = false;
        for command in &first.on_true {
            pushes_value |= Self::item_tree_contains_push(command.as_ref());
            if pushes_value {
                break;
            }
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
        let merged_on_false: Vec<Box<dyn GraphTargetItem>> =
            second.on_true.iter().map(|item| item.clone_box()).collect();
        let merged_on_false_part = second.on_true_part.clone();
        {
            let ifi = list[i + 2]
                .as_any_mut()
                .downcast_mut::<IfItem>()
                .expect("checked");
            ifi.expression = new_expression;
            ifi.on_false = merged_on_false;
            ifi.on_false_part.clone_from(&merged_on_false_part);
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
        if read_temps.contains(&saved_temp) {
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
