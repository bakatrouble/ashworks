// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.helpers.Reference` (ffdec_lib): a mutable cell
//! shared by reference, used in Java to pass results out of callbacks
//! (`BaseLocalData.maxTempIndex`, `gotosUsed`, ...).
//!
//! Rust idiom note: Java shares the cell by reference; here each
//! `Reference` is owned, and sharing goes through `Rc<Reference<T>>`
//! where the Java code shares it (see `BaseLocalDataBase` accessors
//! returning `&Reference<T>` for the common non-shared case).

use std::cell::RefCell;

/// Mutable cell shared by reference (Java `Reference<T>`).
#[derive(Debug)]
pub struct Reference<T> {
    value: RefCell<T>,
}

impl<T> Reference<T> {
    /// Constructs a reference holding `value` (Java `new Reference<>(value)`).
    pub fn new(value: T) -> Self {
        Self {
            value: RefCell::new(value),
        }
    }

    /// Gets the current value (Java `getVal()`); requires `T: Clone`.
    pub fn get_val(&self) -> T
    where
        T: Clone,
    {
        self.value.borrow().clone()
    }

    /// Borrows the current value (Java `getVal()` for non-`Clone` uses).
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.value.borrow())
    }

    /// Replaces the current value (Java `setVal(value)`).
    pub fn set_val(&self, value: T) {
        *self.value.borrow_mut() = value;
    }
}

impl<T: Clone> Clone for Reference<T> {
    fn clone(&self) -> Self {
        Self::new(self.get_val())
    }
}
