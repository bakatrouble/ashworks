// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/helpers/collections/FixItemCounterStack.java`:
//! a stack tracking how many bottom items are
//! "fixed" (not popped since tracking began);
//! the AS1/2 deobfuscator's interpreter uses
//! `allItemsFixed` to know when the whole stack
//! is known-constant.
//!
//! Documented deviations: Java `pop`/`get` throw
//! on empty/out-of-range; the port returns
//! `Option`. The type is generic (Java
//! `Stack<Object>`); `LocalDataArea` instantiates
//! it over `ScriptValue`.

/// Fixed-item counting stack (Java
/// `FixItemCounterStack`).
pub struct FixItemCounterStack<T> {
    items: Vec<T>,
    fix_item_count: i32,
}

impl<T> FixItemCounterStack<T> {
    /// Constructs an empty stack (Java constructor;
    /// `fixItemCount` starts at `Integer.MAX_VALUE`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            fix_item_count: i32::MAX,
        }
    }

    /// Number of items (Java `size()`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// Whether empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Pushes an item (Java `Stack.push`).
    pub fn push(&mut self, value: T) {
        self.items.push(value);
    }

    /// Pops the top item, lowering `fixItemCount`
    /// to the new size when smaller (Java `pop`).
    pub fn pop(&mut self) -> Option<T> {
        let result = self.items.pop();
        if result.is_some() {
            let item_count = i32::try_from(self.items.len()).unwrap_or(i32::MAX);
            if item_count < self.fix_item_count {
                self.fix_item_count = item_count;
            }
        }
        result
    }

    /// Item at 1-based distance from the top
    /// (Java `peek(index)` = `get(size() - index)`;
    /// `peek_at(1)` is the top).
    #[must_use]
    pub fn peek_at(&self, index: i32) -> Option<&T> {
        let offset = usize::try_from(index).ok()?;
        let position = self.items.len().checked_sub(offset)?;
        self.items.get(position)
    }

    /// Top item (Java inherited `Stack.peek`).
    #[must_use]
    pub fn peek_top(&self) -> Option<&T> {
        self.items.last()
    }

    /// Removes the item at a 0-based index from
    /// the bottom, lowering `fixItemCount` to the
    /// index when smaller (Java `remove`).
    pub fn remove_at(&mut self, index: usize) -> Option<T> {
        if index >= self.items.len() {
            return None;
        }
        let index_i32 = i32::try_from(index).unwrap_or(i32::MAX);
        if index_i32 < self.fix_item_count {
            self.fix_item_count = index_i32;
        }
        Some(self.items.remove(index))
    }

    /// Whether all items are fixed (Java
    /// `allItemsFixed`).
    #[must_use]
    pub fn all_items_fixed(&self) -> bool {
        i32::try_from(self.items.len()).unwrap_or(i32::MAX) <= self.fix_item_count
    }

    /// The fixed item count (Java
    /// `getFixItemCount`).
    #[must_use]
    pub fn get_fix_item_count(&self) -> i32 {
        self.fix_item_count
    }

    /// Clears items and resets the counter (Java
    /// `clear`).
    pub fn clear(&mut self) {
        self.fix_item_count = i32::MAX;
        self.items.clear();
    }

    /// Items bottom-to-top (Java `Stack` view).
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }
}

impl<T> Default for FixItemCounterStack<T> {
    fn default() -> Self {
        Self::new()
    }
}
