// SPDX-License-Identifier: LGPL-3.0-or-later
//! Final stack processing of `Graph` (split of
//! `Graph.java`): the `finalProcessStack` base no-op
//! hook. `finalProcess`/`finalProcessAfter`/
//! `finalProcessAll` themselves run on the IR at the
//! conversion boundaries (FLEX-282).

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Final stack processing (Java `finalProcessStack` hook;
    /// base no-op).
    pub fn base_final_process_stack(
        &mut self,
        _stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _path: Option<&str>,
    ) {
    }
}
