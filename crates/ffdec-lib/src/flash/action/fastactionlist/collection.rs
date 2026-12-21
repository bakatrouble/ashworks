// SPDX-License-Identifier: LGPL-3.0-or-later
//! Collection-style accessors of `FastActionList`
//! (Java `Collection` methods + indexed get).

use std::collections::HashSet;

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;

use super::fast_action_list::FastActionList;
use super::fast_action_list::action_key;
use super::fast_action_list_iterator::FastActionListIterator;

impl FastActionList {
    /// Item at index (Java `get(index)` via iterator;
    /// panics on invalid index like Java's `Error`).
    #[must_use]
    pub fn get(&self, index: usize) -> usize {
        let Some(first) = self.first else {
            panic!("Invalid index");
        };
        let mut current = first;
        let mut started = false;
        for _ in 0..index {
            assert!(!(started && current == first), "Invalid index");
            current = self.items[current].next;
            started = true;
        }
        current
    }

    /// Iterator over the list (Java `iterator()`).
    pub fn iterator(&mut self) -> FastActionListIterator<'_> {
        FastActionListIterator::new(self)
    }

    /// Appends an action (Java `Collection.add`).
    pub fn add_action(&mut self, action: Box<dyn Action>) -> usize {
        self.insert_item_after(None, action)
    }

    /// Moves an existing item to the end (Java
    /// `Collection.add(ActionItem)` adaptation).
    pub fn add_existing(&mut self, index: usize) {
        self.move_item_after(None, index);
    }

    /// Whether the item is live in the list (Java
    /// `Collection.contains(ActionItem)`).
    #[must_use]
    pub fn contains_item(&self, index: usize) -> bool {
        self.live.contains(&index)
    }

    /// Whether the action (by identity) is listed (Java
    /// `Collection.contains(Action)`).
    #[must_use]
    pub fn contains_action(&self, action: &dyn Action) -> bool {
        self.action_item_map.contains_key(&action_key(action))
    }

    /// Item index for an action identity (Java map get).
    #[must_use]
    pub fn item_for_action(&self, action: &dyn Action) -> Option<usize> {
        self.action_item_map.get(&action_key(action)).copied()
    }

    /// Whether all items are live members (Java
    /// `containsAll`).
    #[must_use]
    pub fn contains_all_items(&self, indices: &[usize]) -> bool {
        indices.iter().all(|index| self.live.contains(index))
    }

    /// Removes the item (Java `Collection.remove`).
    pub fn remove_existing(&mut self, index: usize) -> bool {
        if self.live.contains(&index) {
            self.remove_item(index);
            true
        } else {
            false
        }
    }

    /// Removes the item for an action identity (Java
    /// `Collection.remove(Action)`).
    pub fn remove_action(&mut self, action: &dyn Action) -> bool {
        match self.item_for_action(action) {
            Some(index) => self.remove_existing(index),
            None => false,
        }
    }

    /// Removes all given items (Java `removeAll`).
    pub fn remove_all_existing(&mut self, indices: &[usize]) -> bool {
        let mut result = false;
        for index in indices {
            result |= self.remove_existing(*index);
        }
        result
    }

    /// Retains only the given items (Java `retainAll`).
    pub fn retain_all_existing(&mut self, keep: &[usize]) -> bool {
        let keep_set: HashSet<usize> = keep.iter().copied().collect();
        let mut modified = false;
        for index in self.live_indices() {
            if !keep_set.contains(&index) {
                self.remove_item(index);
                modified = true;
            }
        }
        modified
    }

    /// Clears the list (Java `clear`; see module doc).
    pub fn clear(&mut self) {
        self.first = None;
        self.size = 0;
        self.live.clear();
        self.action_item_map.clear();
    }

    /// Converts to an action list, renumbering addresses
    /// and jump offsets (Java `toActionList` /
    /// `updateActions`).
    #[must_use]
    pub fn to_action_list(&mut self) -> ActionList {
        self.update_actions()
    }

    /// Collected actions in list order (Java `toArray`
    /// filled form; upstream returns null after filling —
    /// see the module doc of `operations`).
    #[must_use]
    pub fn to_action_vec(&self) -> Vec<Box<dyn Action>> {
        self.live_indices()
            .iter()
            .map(|index| self.items[*index].action.clone_action())
            .collect()
    }
}
