// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.avm2.parser.script`
//! (see the file map).

/// ABC indexing + namespace items (defined in
/// `graph::{abc_indexing,namespace_item}` as graph-layer
/// data); re-exported here for the existing paths.
pub use crate::graph::abc_indexing;
pub use crate::graph::namespace_item;

pub use abc_indexing::AbcIndexing;
pub use namespace_item::NamespaceItem;
