// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/fastactionlist/FastActionListIterator.java`:
//! circular iterator over arena indices with Java's
//! `started` wrap semantics.

use crate::flash::action::action::Action;

use super::fast_action_list::FastActionList;

/// Circular iterator (Java `FastActionListIterator`).
pub struct FastActionListIterator<'a> {
    list: &'a mut FastActionList,
    current: Option<usize>,
    started: bool,
}

impl<'a> FastActionListIterator<'a> {
    /// Constructs at the first item (Java constructor).
    #[must_use]
    pub fn new(list: &'a mut FastActionList) -> Self {
        let current = list.first();
        Self {
            list,
            current,
            started: false,
        }
    }

    /// Constructs at an index (Java `(list, index)`
    /// constructor; panics like Java's `Error` on invalid
    /// index — documented deviation).
    #[must_use]
    pub fn at_index(list: &'a mut FastActionList, index: usize) -> Self {
        let mut iterator = Self::new(list);
        for _ in 0..index {
            assert!(iterator.has_next(), "Invalid index");
            iterator.next_item();
        }
        iterator
    }

    /// Whether a next item exists (Java `hasNext`).
    #[must_use]
    pub fn has_next(&self) -> bool {
        match (self.current, self.list.first()) {
            (None, _) | (Some(_), None) => false,
            (Some(current), Some(first)) => !self.started || current != first,
        }
    }

    /// Returns the current item and advances (Java
    /// `next`).
    pub fn next_item(&mut self) -> usize {
        let result = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        self.current = Some(self.list.items[result].next);
        self.started = true;
        result
    }

    /// Moves to the previous item and returns it (Java
    /// `prev`).
    pub fn prev(&mut self) -> usize {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev = self.list.items[current].prev;
        self.current = Some(prev);
        if Some(prev) == self.list.first() {
            self.started = false;
        }
        prev
    }

    /// Sets the current item (Java `setCurrent`).
    pub fn set_current(&mut self, index: usize) {
        self.current = Some(index);
        if Some(index) == self.list.first() {
            self.started = false;
        }
    }

    /// Removes the just-returned item (Java `remove`:
    /// removes `current.prev`).
    pub fn remove(&mut self) {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev = self.list.items[current].prev;
        self.current = self.list.remove_item(prev);
    }

    /// Adds an action at the current position (Java
    /// `add(Action)`: inserted after prev, cursor moves
    /// past it); returns the inserted arena index.
    pub fn add_action(&mut self, action: Box<dyn Action>) -> usize {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev = self.list.items[current].prev;
        let inserted = self.list.insert_item_after(Some(prev), action);
        self.current = Some(self.list.items[inserted].next);
        inserted
    }

    /// Adds a new action before the previous item
    /// (Java `addBefore(ActionItem)` for fresh items:
    /// `insertItemBefore(item.prev, x)`; cursor
    /// unchanged).
    pub fn add_before_prev(&mut self, action: Box<dyn Action>) -> usize {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev = self.list.items[current].prev;
        self.list.insert_item_before(prev, action)
    }

    /// Sets the jump target of an arena item (Java
    /// `ActionItem.setJumpTarget` on the shared node).
    pub fn set_jump_target_of(&mut self, index: usize, target: Option<usize>) {
        self.list.set_jump_target(index, target);
    }

    /// Adds an existing item at the current position
    /// (Java `add(ActionItem)` adaptation: the item is
    /// moved, see module doc).
    pub fn add_existing(&mut self, index: usize) {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev = self.list.items[current].prev;
        self.list.move_item_after(Some(prev), index);
        self.current = Some(self.list.items[index].next);
    }

    /// Adds an item before the previous item (Java
    /// `addBefore`, preserved as written upstream).
    pub fn add_before_existing(&mut self, index: usize) {
        let current = self.current.unwrap_or_else(|| panic!("iterator exhausted"));
        let prev_prev = {
            let prev = self.list.items[current].prev;
            self.list.items[prev].prev
        };
        self.list.move_item_after(Some(prev_prev), index);
    }

    /// Action at an arena index (Java shares the
    /// `ActionItem` nodes with the iterator).
    #[must_use]
    pub fn action_of(&self, index: usize) -> &dyn Action {
        self.list.item(index).action.as_ref()
    }

    /// Jump target of an arena index, if any (Java
    /// `ActionItem.getJumpTarget`).
    #[must_use]
    pub fn jump_target_of(&self, index: usize) -> Option<usize> {
        self.list.item(index).get_jump_target()
    }

    /// Item at forward offset from the cursor (Java
    /// `peek`).
    #[must_use]
    pub fn peek(&self, offset: usize) -> Option<usize> {
        let mut current = self.current?;
        for _ in 0..offset {
            current = self.list.items[current].next;
        }
        Some(current)
    }
}
