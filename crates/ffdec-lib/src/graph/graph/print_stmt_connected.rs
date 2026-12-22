// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR drain / connected-output helpers of `printGraph`
//! (split of `print_helpers.rs` for the layout limit;
//! step-7 flip): `makeAllCommands` into a `StmtList`
//! and the statement connected-output checkout pair
//! (counterparts of the legacy `CmdList` helpers).

use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::Stmt;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_take_items};

impl GraphContext {
    /// Moves all stack items into a shared command list (Java
    /// `makeAllCommands` on a list; step-7 flip onto
    /// `StmtList` via the stack's IR drain).
    pub fn make_all_commands_cmd(
        &self,
        cx: &PrintCx<'_>,
        list: &StmtList,
        stack: &mut TranslateStack,
    ) {
        let ld = cx.ir_ld();
        let dialect = cx.dialect();
        let mut drained: Vec<Stmt> = Vec::new();
        stack.finish_block_stmts(&mut drained, true, &ld, dialect);
        sl_extend_plain(list, drained);
    }

    /// Checks out a statement list into the stack's IR
    /// connected output (step-7 counterpart of
    /// `stack_set_connected`).
    pub fn stack_set_connected_stmt(
        &self,
        stack: &mut TranslateStack,
        list: &StmtList,
        prev_size: usize,
    ) {
        if stack
            .connected_stmt_origin
            .as_ref()
            .is_some_and(|origin| Rc::ptr_eq(origin, list))
        {
            self.stack_restore_connected_stmt(stack, list);
        }
        stack.set_connected_stmt_output(prev_size, sl_take_items(list));
        stack.connected_stmt_origin = Some((*list).clone());
    }

    /// Restores the IR connected output back into its
    /// list cell (step-7 counterpart of
    /// `stack_restore_connected`).
    pub fn stack_restore_connected_stmt(&self, stack: &mut TranslateStack, list: &StmtList) {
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
}
