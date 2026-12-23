// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR drain / connected-output helpers of `printGraph`
//! (split of `print_helpers.rs` for the layout limit;
//! step-7 flip): `makeAllCommands` into a `StmtList`
//! and the statement connected-output checkout pair
//! (counterparts of the legacy `CmdList` helpers).

use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::ir::Stmt;
use crate::graph::ir::print_arena::{StmtList, sl_extend_plain, sl_take_items};
use crate::graph::print::print_state::PrintCx;
use crate::graph::translate_stack::TranslateStack;

pub fn make_all_commands_cmd(
    _graph: &GraphContext,
    cx: &PrintCx<'_>,
    list: &StmtList,
    stack: &mut TranslateStack,
) {
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    let mut drained: Vec<Stmt> = Vec::new();
    stack.finish_block_stmts(&mut drained, true, &ld.shared, &ld.state, dialect);
    sl_extend_plain(list, drained);
}

pub fn stack_set_connected_stmt(
    graph: &GraphContext,
    stack: &mut TranslateStack,
    list: &StmtList,
    prev_size: usize,
) {
    if stack
        .connected_stmt_origin
        .as_ref()
        .is_some_and(|origin| Rc::ptr_eq(origin, list))
    {
        stack_restore_connected_stmt(graph, stack, list);
    }
    stack.set_connected_stmt_output(prev_size, sl_take_items(list));
    stack.connected_stmt_origin = Some((*list).clone());
}

pub fn stack_restore_connected_stmt(
    _graph: &GraphContext,
    stack: &mut TranslateStack,
    list: &StmtList,
) {
    stack.connected_stmt_origin = None;
    if let Some(items) = stack.take_connected_stmt_output() {
        let mut borrowed = list.borrow_mut();
        let existing = borrowed.take_all();
        for stmt in items {
            borrowed.add(stmt);
        }
        for stmt in existing {
            borrowed.add(stmt);
        }
    }
}
