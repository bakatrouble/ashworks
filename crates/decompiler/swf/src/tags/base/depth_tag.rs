// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.DepthTag`.

/// Depth-bearing tag (Java `DepthTag` interface).
pub trait DepthTag {
    /// Depth getter (Java `getDepth`).
    fn get_depth(&self) -> i32;

    /// Depth setter (Java `setDepth`).
    fn set_depth(&mut self, depth: i32);
}
