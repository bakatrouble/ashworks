// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.SimpleValue` (interface).
//!
//! Java: `boolean isSimpleValue()`. Items whose value can be read
//! back directly from output (see `TranslateStack.popFromOutput`).

/// Simple value interface (Java `SimpleValue`).
pub trait SimpleValue {
    /// Whether this is a simple value (Java `isSimpleValue()`).
    fn is_simple_value(&self) -> bool;
}
