// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-trait category filter and the synthesized
//! `[Embed]`/SWF metadata line helpers used by the AS3
//! script exporter (Java `InstanceInfo` embed lines).
//! The legacy `TraitClass.toString` token printers that
//! lived here were retired: production declarations go
//! through `decl_tokens` IR statements + `ir::lower`.

/// Trait category filter (Java `Class[]`
/// traitTypes varargs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraitKindFilter {
    /// Slot/const traits.
    SlotConst,
    /// Method/getter/setter traits.
    MethodGetterSetter,
    /// Function traits.
    Function,
    /// Class traits.
    Class,
}

pub mod embed;
pub mod prefetch;

pub use embed::{embed_lines_by_class, swf_metadata_line_by_class};
