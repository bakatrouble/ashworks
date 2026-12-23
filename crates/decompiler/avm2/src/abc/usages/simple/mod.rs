// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/abc/usages/simple`: the ABC walker
//! (`ABCWalker`), the simple usage detector
//! (`ABCSimpleUsageDetector`) and the unused-item
//! cleaner (`ABCCleaner`), over in-tree
//! `ash_abc_core::structured::Abc` records.

pub mod cleaner;
pub mod detector;
pub mod walker;

pub use cleaner::AbcCleaner;
pub use detector::{AbcSimpleUsageDetector, ItemKind};
pub use walker::{AbcWalker, WalkType, find_body_index, walk_abc};
