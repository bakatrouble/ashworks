// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/fastactionlist/FastActionList.java`
//! (core list surgery; bulk operations live in
//! `operations`).
//!
//! Documented deviations (arena adaptation, see the
//! `action_item` module doc):
//! - Actions are cloned into the arena on construction
//!   (Java shares the source list's action objects).
//! - `actionItemMap` identity becomes data-pointer keys
//!   of the arena boxes; construction-time container /
//!   jump resolution maps source indices positionally
//!   onto arena indices (identical at construction).
//! - Inserting an already-listed item (`add`/`addAll`)
//!   unlinks it from its old position first (upstream
//!   rewires the shared node's pointers in place).
//! - `clear()` also drops the identity indexes (upstream
//!   only resets first/size).

use std::collections::{HashMap, HashSet};

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;

use super::action_item::FastActionItem;

/// Identity key of an action box (Java `HashMap<Action,
/// ActionItem>` with default identity equality).
pub(super) fn action_key(action: &dyn Action) -> usize {
    std::ptr::addr_of!(*action).cast::<()>() as usize
}

/// Circular doubly-linked action list (Java
/// `FastActionList`).
pub struct FastActionList {
    pub(super) items: Vec<FastActionItem>,
    pub(super) first: Option<usize>,
    pub(super) size: usize,
    pub(super) action_item_map: HashMap<usize, usize>,
    pub(super) live: HashSet<usize>,
    pub(super) charset: String,
    pub(super) version: i32,
}

impl FastActionList {
    /// Constructs from an action list (Java constructor):
    /// clones actions in order, then resolves container
    /// lasts and jump targets.
    #[must_use]
    pub fn new(actions: &ActionList) -> Self {
        let mut list = Self {
            items: Vec::new(),
            first: None,
            size: 0,
            action_item_map: HashMap::new(),
            live: HashSet::new(),
            charset: actions.charset.clone(),
            version: actions.version,
        };
        for action in &actions.actions {
            list.insert_item_after(None, action.clone_action());
        }
        list.size = actions.actions.len();
        list.init_container_last_actions(actions);
        list.init_jumps(actions);
        list
    }

    /// Charset (Java `getCharset`).
    #[must_use]
    pub fn get_charset(&self) -> &str {
        &self.charset
    }

    /// Arena item by index (dead nodes included).
    #[must_use]
    pub fn item(&self, index: usize) -> &FastActionItem {
        &self.items[index]
    }

    /// Mutable arena item by index.
    pub fn item_mut(&mut self, index: usize) -> &mut FastActionItem {
        &mut self.items[index]
    }

    /// Number of live items (Java `size()`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }

    /// Whether empty (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// First live item (Java `first()`).
    #[must_use]
    pub fn first(&self) -> Option<usize> {
        self.first
    }

    /// Last live item = first's prev (Java `last()`).
    #[must_use]
    pub fn last(&self) -> Option<usize> {
        self.first.map(|first| self.items[first].prev)
    }

    /// Live indices in list order from the first item.
    #[must_use]
    pub fn live_indices(&self) -> Vec<usize> {
        let mut result = Vec::new();
        if let Some(first) = self.first {
            let mut current = first;
            loop {
                result.push(current);
                current = self.items[current].next;
                if current == first {
                    break;
                }
            }
        }
        result
    }

    /// Inserts a new action after `after` (Java
    /// `insertItemAfter(item, action)`; `None` appends at
    /// the end, or starts the list when empty).
    pub fn insert_item_after(&mut self, after: Option<usize>, action: Box<dyn Action>) -> usize {
        let key = action_key(action.as_ref());
        let index = self.items.len();
        self.items.push(FastActionItem::new(action));
        self.link_after(after, index);
        self.size += 1;
        self.action_item_map.insert(key, index);
        self.live.insert(index);
        index
    }

    fn link_after(&mut self, after: Option<usize>, index: usize) {
        match (after, self.first) {
            (None, None) => {
                self.first = Some(index);
                self.items[index].next = index;
                self.items[index].prev = index;
            }
            (None, Some(first)) => {
                let tail = self.items[first].prev;
                self.link_after(Some(tail), index);
            }
            (Some(after_idx), _) => {
                let old_next = self.items[after_idx].next;
                self.items[index].prev = after_idx;
                self.items[index].next = old_next;
                self.items[after_idx].next = index;
                self.items[old_next].prev = index;
            }
        }
    }

    /// Inserts a new action before `item` (Java
    /// `insertItemBefore(item, action)`).
    pub fn insert_item_before(&mut self, item: usize, action: Box<dyn Action>) -> usize {
        let prev = self.items[item].prev;
        let index = self.insert_item_after(Some(prev), action);
        if self.first == Some(item) {
            self.first = Some(index);
        }
        index
    }

    fn unlink(&mut self, index: usize) {
        let (prev, next) = (self.items[index].prev, self.items[index].next);
        if self.first == Some(index) {
            if next == index {
                self.first = None;
            } else {
                self.first = Some(next);
                self.items[next].prev = prev;
                self.items[prev].next = next;
            }
        } else {
            self.items[prev].next = next;
            self.items[next].prev = prev;
        }
    }

    /// Moves an existing live item to after `after`
    /// (port adaptation of Java's shared-node insert;
    /// `None` appends at the end).
    pub fn move_item_after(&mut self, after: Option<usize>, index: usize) {
        if !self.live.contains(&index) {
            return;
        }
        self.unlink(index);
        self.link_after(after, index);
    }

    /// Removes the item, retargeting incoming jumps to
    /// its successor and container lasts to its
    /// predecessor (Java `removeItem`); returns the next
    /// item index (`None` when the list emptied).
    pub fn remove_item(&mut self, index: usize) -> Option<usize> {
        if !self.live.contains(&index) {
            return None;
        }
        let (prev, next) = (self.items[index].prev, self.items[index].next);
        let sole = next == index;
        let next_ret = if sole { None } else { Some(next) };
        self.unlink(index);
        self.size -= 1;
        self.live.remove(&index);
        let key = action_key(self.items[index].action.as_ref());
        self.action_item_map.remove(&key);
        self.remove_jump_target(index);
        self.remove_container_last_actions(index);
        let jumpers = self.items[index].jumps_here.clone();
        for jumper in jumpers {
            if self.live.contains(&jumper) {
                self.set_jump_target(jumper, next_ret);
            }
        }
        let containers = self.items[index].last_action_of.clone();
        for container in containers {
            if self.live.contains(&container) {
                self.replace_container_last_action(container, index, prev);
            }
        }
        next_ret
    }

    /// Detaches the item's jump target (Java
    /// `ActionItem.removeJumpTarget`).
    pub fn remove_jump_target(&mut self, index: usize) {
        if let Some(target) = self.items[index].jump_target.take() {
            self.items[target].jumps_here.retain(|j| *j != index);
        }
    }

    /// Sets the item's jump target (Java
    /// `ActionItem.setJumpTarget`).
    pub fn set_jump_target(&mut self, index: usize, target: Option<usize>) {
        self.remove_jump_target(index);
        if let Some(target_idx) = target {
            if !self.items[target_idx].jumps_here.contains(&index) {
                self.items[target_idx].jumps_here.push(index);
            }
            self.items[index].jump_target = Some(target_idx);
        }
    }

    /// Replaces jump targets (Java `replaceJumpTargets`).
    pub fn replace_jump_targets(&mut self, target: usize, new_target: Option<usize>) {
        let jumpers = self.items[target].jumps_here.clone();
        for jumper in jumpers {
            self.set_jump_target(jumper, new_target);
        }
    }

    /// Drops container-last registrations of the item
    /// (Java `ActionItem.removeContainerLastActions`).
    pub fn remove_container_last_actions(&mut self, index: usize) {
        if let Some(lasts) = self.items[index].container_last_actions.take() {
            for last in lasts.into_iter().flatten() {
                self.items[last].last_action_of.retain(|c| *c != index);
            }
        }
    }

    /// Sets container last actions (Java
    /// `ActionItem.setContainerLastActions`).
    pub fn set_container_last_actions(&mut self, index: usize, lasts: Vec<Option<usize>>) {
        self.remove_container_last_actions(index);
        for last in lasts.iter().flatten() {
            if !self.items[*last].last_action_of.contains(&index) {
                self.items[*last].last_action_of.push(index);
            }
        }
        self.items[index].container_last_actions = Some(lasts);
    }

    /// Replaces one container last action (Java
    /// `ActionItem.replaceContainerLastAction`).
    pub fn replace_container_last_action(
        &mut self,
        container: usize,
        old_item: usize,
        new_item: usize,
    ) {
        self.items[old_item]
            .last_action_of
            .retain(|c| *c != container);
        if !self.items[new_item].last_action_of.contains(&container) {
            self.items[new_item].last_action_of.push(container);
        }
        if let Some(lasts) = self.items[container].container_last_actions.as_mut() {
            for entry in lasts.iter_mut() {
                if *entry == Some(old_item) {
                    *entry = Some(new_item);
                }
            }
        }
    }
}
