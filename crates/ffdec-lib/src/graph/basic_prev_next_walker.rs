// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.BasicPrevNextWalker`:
//! uses only `nextParts` + `refs`.
//!
//! Java returns the live lists; Rust returns clones (ownership).
//! Callers must not rely on mutating the returned list to affect
//! the part (see `IgnoreEdgesPrevNextWalker` note in the file map).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::prev_next_walker::PrevNextWalker;

/// Basic prev-next walker (Java `BasicPrevNextWalker`).
#[derive(Debug, Default, Clone, Copy)]
pub struct BasicPrevNextWalker;

impl PrevNextWalker for BasicPrevNextWalker {
    fn get_prev(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        node.borrow().refs.clone()
    }

    fn get_next(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        node.borrow().next_parts.clone()
    }
}
