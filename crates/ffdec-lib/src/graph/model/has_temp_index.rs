// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.HasTempIndex`.

/// Item carrying a temporary index (Java `HasTempIndex`).
pub trait HasTempIndex {
    /// Temporary index (Java `getTempIndex()`).
    fn get_temp_index(&self) -> i32;
}
