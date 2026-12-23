// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.IntegerValueTypeItem`.

/// Interface for items that have an integer value type (Java
/// `IntegerValueTypeItem`).
pub trait IntegerValueTypeItem {
    /// Integer value (Java `intValue()`).
    fn int_value(&self) -> i32;
}
