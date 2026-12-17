// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.ThrowPrevNextWalker`:
//! prev/next walker which also uses try/catch (throw) edges.
//!
//! Java maps are keyed by `GraphPart` (`LinkedHashMap`); Rust keys
//! by `(start, end)` ([`part_key`]) preserving each value list's
//! insertion order, which for `getPrev` matches Java's
//! refs-then-reverse-throw order and negative-start filtering.

use std::collections::HashMap;

use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_state::ThrowState;

/// Throw prev-next walker (Java `ThrowPrevNextWalker`).
#[derive(Debug, Default)]
pub struct ThrowPrevNextWalker {
    /// Throwing part key -> target parts (Java `throwMap`).
    pub throw_map: HashMap<(i32, i32), Vec<GraphPartRef>>,
    /// Target part key -> throwing parts (Java `reverseThrowMap`).
    pub reverse_throw_map: HashMap<(i32, i32), Vec<GraphPartRef>>,
}

impl ThrowPrevNextWalker {
    /// Constructs the walker from throw states (Java constructor).
    #[must_use]
    pub fn new(throw_states: &[ThrowState]) -> Self {
        let mut walker = Self::default();
        for ts in throw_states {
            for part in &ts.throwing_parts {
                // Java adds `ts.targetPart` unconditionally (null
                // would NPE downstream); Graph always sets it for
                // states reaching this walker, so skip when absent.
                if let Some(target) = &ts.target_part {
                    walker
                        .throw_map
                        .entry(part_key(part))
                        .or_default()
                        .push(target.clone());
                }
            }
            if let Some(target) = &ts.target_part {
                walker
                    .reverse_throw_map
                    .entry(part_key(target))
                    .or_default()
                    .extend(ts.throwing_parts.iter().cloned());
            }
        }
        walker
    }
}

impl PrevNextWalker for ThrowPrevNextWalker {
    fn get_prev(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        let mut ret = node.borrow().refs.clone();
        if let Some(list) = self.reverse_throw_map.get(&part_key(node)) {
            ret.extend(list.iter().cloned());
        }
        ret.retain(|part| part.borrow().start >= 0);
        ret
    }

    fn get_next(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        let mut ret = node.borrow().next_parts.clone();
        if let Some(list) = self.throw_map.get(&part_key(node)) {
            ret.extend(list.iter().cloned());
        }
        ret
    }
}
