// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR statement drain of `TranslateStack`
//! (FLEX-282 step 7 flip infra; split of
//! `translate_stack::output` for the layout gate):
//! `finishBlock` into a statement list.

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::translate_stack::output::is_branch_stack_resistant;
use crate::ir::node::Node;
use crate::ir::{ExprKind, ExprRef, Stmt};

/// Conversion seam for queue items (flip infra).
pub(super) type ConvListFn<'a> = &'a mut (dyn FnMut(&[Box<dyn GraphTargetItem>]) -> Vec<Stmt> + 'a);

impl TranslateStack {
    /// Sets the IR connected output (step 7 flip
    /// infra; counterpart of `set_connected_output`):
    /// restores any pending stmt checkout into its
    /// origin cell first, then takes ownership.
    pub fn set_connected_stmt_output(
        &mut self,
        prev_output_size: usize,
        connected_output: Vec<Stmt>,
    ) {
        if self.connected_stmt_output.is_some()
            && let Some(origin) = self.connected_stmt_origin.take()
            && let Some(pending) = self.connected_stmt_output.take()
        {
            let mut borrowed = origin.borrow_mut();
            let existing = borrowed.take_all();
            for stmt in pending {
                borrowed.add(stmt);
            }
            for stmt in existing {
                borrowed.add(stmt);
            }
        }
        self.prev_output_size = prev_output_size;
        self.connected_stmt_output = Some(connected_output);
    }

    /// Takes the IR connected output back.
    pub fn take_connected_stmt_output(&mut self) -> Option<Vec<Stmt>> {
        self.connected_stmt_output.take()
    }

    /// Appends to the IR connected output when a
    /// stmt checkout is active (step 7 flip seam;
    /// legacy connected output untouched).
    pub fn add_to_output_stmt(&mut self, stmt: Stmt) {
        if let Some(output) = &mut self.connected_stmt_output {
            output.push(stmt);
        }
    }

    /// Java `finishBlock(List, boolean)` into an IR
    /// statement list (FLEX-282 step 7 flip infra;
    /// mirrors `finish_block_impl`): leftover stack
    /// values splice in as pushes (or bare statements
    /// at exit tails), then the output queue appends.
    /// Item expressions come from the aligned
    /// dual-carry `ir_items` when recorded, else
    /// `conv_expr`; queue items convert via
    /// `conv_list`.
    #[allow(
        clippy::too_many_arguments,
        reason = "Java finishBlock inputs plus conversion seams"
    )]
    #[expect(
        dead_code,
        reason = "step 7 flip in progress; caller lands with the print family flip"
    )]
    pub(crate) fn finish_block_stmts(
        &mut self,
        out: &mut Vec<Stmt>,
        make_branch: bool,
        conv_expr: &mut dyn FnMut(&dyn GraphTargetItem) -> ExprRef,
        conv_list: ConvListFn<'_>,
    ) {
        if self.connected_output.is_none() && self.connected_stmt_output.is_none() {
            return;
        }
        if self.do_no_push_items_to_output {
            let queue_boxes: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut self.output_queue)
                .into_iter()
                .map(Node::into_legacy)
                .collect();
            out.extend(conv_list(&queue_boxes));
            return;
        }
        let mut clen = out.len();
        let mut is_exit = false;
        if let Some(last) = self.output_queue.last()
            && self.discards_stack(last.legacy())
        {
            is_exit = true;
        }
        if clen > 0 && matches!(out[clen - 1], Stmt::ScriptEnd(_)) {
            clen -= 1;
            is_exit |= !self.preserve_stack_on_script_end;
        }
        if clen > 0 && is_exit_stmt_ir(&out[clen - 1]) {
            is_exit = true;
            clen -= 1;
        }
        if clen > 0 && matches!(out[clen - 1], Stmt::Break { .. }) {
            clen -= 1;
        }
        if clen > 0 && matches!(out[clen - 1], Stmt::Continue { .. }) {
            clen -= 1;
        }
        let stack_items: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut self.items);
        let stack_ir: Vec<Option<ExprRef>> = std::mem::take(&mut self.ir_items);
        let mut retained: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut retained_ir: Vec<Option<ExprRef>> = Vec::new();
        let mut wrapped: Vec<Stmt> = Vec::new();
        for (index, item) in stack_items.into_iter().enumerate() {
            let ir = stack_ir.get(index).cloned().flatten();
            if make_branch && is_branch_stack_resistant(item.as_ref()) {
                retained_ir.push(ir);
                retained.push(item);
                continue;
            }
            if item.as_any().downcast_ref::<PopItem>().is_none() {
                let expr = ir.unwrap_or_else(|| conv_expr(item.as_ref()));
                wrapped.push(if is_exit {
                    Stmt::Expr(expr)
                } else {
                    Stmt::Push {
                        value: Some(expr),
                        as_comment: false,
                    }
                });
            }
        }
        self.items = retained;
        self.ir_items = retained_ir;
        let tail: Vec<Stmt> = out.drain(clen..).collect();
        out.extend(wrapped);
        out.extend(tail);
        let queue_boxes: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut self.output_queue)
            .into_iter()
            .map(Node::into_legacy)
            .collect();
        out.extend(conv_list(&queue_boxes));
    }
}

/// Exit-item predicate over IR statements (kept in
/// sync with `ir::resolve_pops::is_exit_stmt`:
/// ScriptEnd/Return/Throw/Invalid forms).
fn is_exit_stmt_ir(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::ScriptEnd(_) | Stmt::Return(_) | Stmt::Throw(_))
        || matches!(stmt, Stmt::Text(text, _) if text.starts_with("§§invalid("))
        || matches!(
            stmt,
            Stmt::Expr(e) if matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "InvalidAvm2Item")
        )
}
