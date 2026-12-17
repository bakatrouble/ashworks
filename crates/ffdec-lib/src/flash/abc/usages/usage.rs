// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Usage.java` (flash/abc/usages/Usage.java:24-48).
//! The ABC back-reference (`getAbc`) has no in-tree
//! equivalent on usage records (detector works over
//! one `&Abc`).

/// One detected usage (Java `Usage`).
pub trait Usage {
    /// Usage index (Java `getIndex`).
    fn get_index(&self) -> usize;

    /// Usage kind (Java `getKind`).
    fn get_kind(&self) -> &'static str;
}
