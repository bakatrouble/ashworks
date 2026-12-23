// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ConstantPoolTooBigException.java`:
//! raised when an action constant pool exceeds the
//! SWF limit.

/// Constant pool too big (Java
/// `ConstantPoolTooBigException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Constant pool too big. index={}, size={}", .index, .size)]
pub struct ConstantPoolTooBigException {
    /// Index of the new item (Java `index`).
    pub index: i32,
    /// Pool size (Java `size`).
    pub size: i32,
}

impl ConstantPoolTooBigException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub const fn new(index: i32, size: i32) -> Self {
        Self { index, size }
    }
}
