// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-trait category filter and the synthesized
//! `[Embed]`/SWF metadata line helpers used by the AS3
//! script exporter (Java `InstanceInfo` embed lines).
//! The legacy `TraitClass.toString` token printers that
//! lived here were retired: production declarations go
//! through `decl_tokens` IR statements + `ir::lower`.

pub mod embed;
pub mod prefetch;

/// Trait category filter (defined in
/// `graph::decl_tokens`); re-exported here.
pub use crate::graph::decl_tokens::TraitKindFilter;

pub use embed::{embed_lines_by_class, swf_metadata_line_by_class};
