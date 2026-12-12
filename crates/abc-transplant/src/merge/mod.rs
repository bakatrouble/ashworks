// SPDX-License-Identifier: LGPL-3.0-or-later
//! Merge-in-place transplant (FFDec `mergeABC` + replacer tail parity).
//!
//! Unlike delete+append (which breaks script-init order — a moved component
//! is undefined when its surviving WatcherSetupUtil init runs), this merges
//! the fresh ABC *into* the app ABC exactly like FFDec's
//! `MxmlcAs3ScriptReplacer`: constant pools merge with dedup,
//! methods/classes/scripts/bodies append with full index remapping
//! (including branch-offset fixups on u30 growth), added scripts return to
//! the deleted script's position, and added classes reorganize back to the
//! deleted class's position (parents must be defined earlier).
//!
//! Vendored-semantics reference: `ABC.mergeABC`, `ABC.mergeTraits`,
//! `AVM2ConstantPool.merge`, `AVM2Instruction.setOperand(s)`,
//! `AVM2Code.updateOffsets`, `ABC.reorganizeClasses`,
//! `MxmlcAs3ScriptReplacer.replaceScript`.

mod batch;
mod fixup;
pub(crate) mod poolkeys;
mod pools;
mod tables;

pub use batch::transplant_replace_batch;
pub use fixup::reorganize_classes;
pub use pools::merge_pool;
pub use tables::{merge_bodies, merge_tables};

use crate::axis::Remap;
use std::collections::HashMap;

/// Index maps: fresh-wire-index → app-wire-index for pools (0 → 0), and
/// fresh-position → app-position for methods/classes/metadata.
#[derive(Default, Debug)]
pub struct MergeMaps {
    pub strings: HashMap<u32, u32>,
    pub ints: HashMap<u32, u32>,
    pub uints: HashMap<u32, u32>,
    pub doubles: HashMap<u32, u32>,
    pub namespaces: HashMap<u32, u32>,
    pub nssets: HashMap<u32, u32>,
    pub multinames: HashMap<u32, u32>,
    pub methods: HashMap<u32, u32>,
    pub classes: HashMap<u32, u32>,
    pub metadata: HashMap<u32, u32>,
}

impl MergeMaps {
    /// PoolDomain-map views: one [`Remap`] per axis so table kinds cannot mix.
    #[must_use]
    pub(crate) fn strings_remap(&self) -> Remap<'_> {
        Remap::pool(&self.strings)
    }
    #[must_use]
    pub(crate) fn namespaces_remap(&self) -> Remap<'_> {
        Remap::pool(&self.namespaces)
    }
    #[must_use]
    pub(crate) fn multinames_remap(&self) -> Remap<'_> {
        Remap::pool(&self.multinames)
    }
    #[must_use]
    pub(crate) fn methods_remap(&self) -> Remap<'_> {
        Remap::pool(&self.methods)
    }
    #[must_use]
    pub(crate) fn classes_remap(&self) -> Remap<'_> {
        Remap::pool(&self.classes)
    }
}

/// Merge-in-place transplant report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub removed_scripts: usize,
    pub removed_classes: usize,
    pub removed_methods: usize,
    pub added_scripts: usize,
    pub added_classes: usize,
    pub added_methods: usize,
    pub added_bodies: usize,
}

impl std::ops::AddAssign for MergeReport {
    fn add_assign(&mut self, rhs: Self) {
        self.removed_scripts += rhs.removed_scripts;
        self.removed_classes += rhs.removed_classes;
        self.removed_methods += rhs.removed_methods;
        self.added_scripts += rhs.added_scripts;
        self.added_classes += rhs.added_classes;
        self.added_methods += rhs.added_methods;
        self.added_bodies += rhs.added_bodies;
    }
}

impl std::fmt::Display for MergeReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "removed {}/{}/{} added {}/{}/{}/{}",
            self.removed_scripts,
            self.removed_classes,
            self.removed_methods,
            self.added_scripts,
            self.added_classes,
            self.added_methods,
            self.added_bodies
        )
    }
}

// Batch entry point lives in `batch`; no per-file fallback remains.
