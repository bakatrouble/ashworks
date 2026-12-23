// SPDX-License-Identifier: LGPL-3.0-or-later
//! Final stack processing of `Graph` (split of
//! `Graph.java`): the `finalProcessStack` base no-op
//! hook. `finalProcess`/`finalProcessAfter`/
//! `finalProcessAll` themselves run on the IR at the
//! conversion boundaries.

use crate::graph::GraphContext;
use crate::graph::ir::Stmt;
use crate::graph::translate_stack::TranslateStack;

pub fn base_final_process_stack(
    _graph: &mut GraphContext,
    _stack: &mut TranslateStack,
    _output: &mut Vec<Stmt>,
    _path: Option<&str>,
) {
}
