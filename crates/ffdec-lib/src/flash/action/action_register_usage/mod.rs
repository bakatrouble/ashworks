// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ActionRegisterUsage`: register reads
//! reached by individual AVM1 register writes before
//! the next write on each control-flow path. Nested
//! functions have separate lifetimes; with/try
//! sections share the enclosing analysis.
//!
//! Documented deviations: Java `Node` objects/sets
//! port as indices into a node arena (identity =
//! index); the reads map keys by store action
//! address (port actions are cloned at boundaries);
//! `checkInterrupted` is dropped (no cancellable
//! worker port); node-set iteration order differs
//! from Java `HashSet` (BFS discovery order here).

use std::collections::{HashSet, VecDeque};

use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;

use super::action_graph_source::ActionGraphSource;
use super::swf4::push::{ActionPush, PushValue};
use super::swf5::field::ActionDefineFunction;
use super::swf7::field::ActionDefineFunction2;

pub mod block_try_inputs;
pub mod flow;

use crate::graph::item_arena::SourceId;
use crate::graph::unit_arena::must_source_rc;
use flow::Flow;

/// Register reads per write (Java `ActionRegisterUsage`).
pub struct ActionRegisterUsage {
    reads: Vec<(i64, Vec<GraphSourceItemPos>)>,
}

impl ActionRegisterUsage {
    /// Calculates register usage in a complete script
    /// or function (Java constructor).
    #[must_use]
    pub fn new(code: &ActionGraphSource, start_ip: i32) -> Self {
        let mut ret = Self { reads: Vec::new() };
        if start_ip > 0 {
            let prev = code.get(start_ip - 1);
            let prev_rc = must_source_rc(prev);
            let any = prev_rc.source_as_any();
            if any.downcast_ref::<ActionDefineFunction>().is_none()
                && any.downcast_ref::<ActionDefineFunction2>().is_none()
            {
                return ret;
            }
        }
        let mut flow = Flow::new(code.size());
        let entry = flow.build(code, start_ip);
        let mut reachable: Vec<usize> = Vec::new();
        let mut reached: HashSet<usize> = HashSet::new();
        let mut pending: VecDeque<usize> = VecDeque::from([entry]);
        while let Some(node) = pending.pop_front() {
            if reached.insert(node) {
                reachable.push(node);
                pending.extend(flow.nodes[node].next.iter().copied());
            }
        }
        for store in reachable {
            let written = flow.nodes[store].written_register;
            if written < 0 {
                continue;
            }
            let Some(store_action) = flow.nodes[store].action else {
                continue;
            };
            let mut usages: Vec<GraphSourceItemPos> = Vec::new();
            let mut visited: HashSet<usize> = HashSet::new();
            let mut pending: VecDeque<usize> = flow.nodes[store].next.iter().copied().collect();
            let mut complete = true;
            while let Some(node) = pending.pop_front() {
                if !visited.insert(node) {
                    continue;
                }
                complete &= !flow.nodes[node].barrier;
                if flow.nodes[node].written_register == written {
                    continue;
                }
                if let Some(action) = &flow.nodes[node].action
                    && !action.is_ignored()
                    && let Some(push) = must_source_rc(*action)
                        .source_as_any()
                        .downcast_ref::<ActionPush>()
                {
                    for (pos, value) in push.values.iter().enumerate() {
                        if let PushValue::Register(reg) = value
                            && reg.number == written
                        {
                            let pos32 = i32::try_from(pos).unwrap_or(i32::MAX);
                            usages.push(GraphSourceItemPos::new(*action, pos32));
                        }
                    }
                }
                pending.extend(flow.nodes[node].next.iter().copied());
            }
            if complete {
                ret.reads.push((store_action.get_address(), usages));
            }
        }
        ret
    }

    /// Snapshot of the reads map by store address
    /// (`(store address, [(read address, read pos)])`;
    ///  AS2 boundary capture).
    #[must_use]
    pub fn reads_by_address(&self) -> Vec<(i64, Vec<(i64, i32)>)> {
        self.reads
            .iter()
            .map(|(addr, usages)| {
                (
                    *addr,
                    usages
                        .iter()
                        .map(|pos| (pos.item.get_address(), pos.pos))
                        .collect(),
                )
            })
            .collect()
    }

    /// Reads for a register write (Java `getReads`):
    /// distinct read sites, or `None` when the write
    /// is unreachable or crosses an unknown boundary.
    /// Matching is by action address (documented
    /// deviation: Java identity).
    #[must_use]
    pub fn get_reads(&self, store: SourceId) -> Option<&[GraphSourceItemPos]> {
        let address = store.get_address();
        self.reads
            .iter()
            .find(|(addr, _)| *addr == address)
            .map(|(_, usages)| usages.as_slice())
    }
}
