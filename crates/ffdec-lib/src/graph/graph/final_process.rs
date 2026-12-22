// SPDX-License-Identifier: LGPL-3.0-or-later
//! Final stack processing of `Graph` (split of
//! `Graph.java`): the `finalProcessStack` base no-op
//! hook. `finalProcess`/`finalProcessAfter`/
//! `finalProcessAll` themselves run on the IR at the
//! conversion boundaries.

use crate::graph::graph::GraphContext;
use crate::graph::translate_stack::TranslateStack;

impl GraphContext {
    /// Final stack processing (Java `finalProcessStack` hook;
    /// base no-op).
    pub fn base_final_process_stack(
        &mut self,
        _stack: &mut TranslateStack,
        _output: &mut Vec<crate::ir::Stmt>,
        _path: Option<&str>,
    ) {
    }
}
