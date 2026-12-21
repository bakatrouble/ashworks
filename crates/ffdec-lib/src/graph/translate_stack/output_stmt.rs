// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR statement drain of `TranslateStack`
//! (step 7 flip infra; split of
//! `translate_stack::output` for the layout limit):
//! `finishBlock` into a statement list.

use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::translate_stack::output::is_branch_stack_resistant;
use crate::ir::convert::{ConvertCtx, convert_expr};
use crate::ir::node::Node;
use crate::ir::{Dialect, ExprKind, ExprRef, Stmt};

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
    /// statement list (step-7 flip; mirrors
    /// `finish_block_impl`): leftover stack values
    /// splice in as pushes (or bare statements at exit
    /// tails), then the output queue appends. Item
    /// expressions come from the aligned dual-carry
    /// `ir_items` when recorded, else convert on demand
    /// with the stack's conversion memo (as `pop_ir`).
    pub(crate) fn finish_block_stmts(
        &mut self,
        out: &mut Vec<Stmt>,
        make_branch: bool,
        ld: &LocalData,
        dialect: Dialect,
    ) {
        // Java `finishBlock` early-returns only when
        // `connectedOutput == null`. Every flip caller passes
        // the explicit statement list Java passes beside a
        // still-connected output (in Java the connected list
        // aliases that list and stays set after `printGraph`
        // returns; the flip restores the checkout instead),
        // so the drain always runs for these callers.
        if self.do_no_push_items_to_output {
            let queue_boxes: Vec<crate::graph::item_arena::ItemId> =
                crate::graph::item_arena::ids_from_boxes(
                    std::mem::take(&mut self.output_queue)
                        .into_iter()
                        .map(Node::into_legacy)
                        .collect(),
                );
            out.extend(self.convert_queue_ir(&queue_boxes, ld, dialect));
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
        let stack_ids: Vec<ItemId> = std::mem::take(&mut self.items);
        let stack_ir: Vec<Option<ExprRef>> = std::mem::take(&mut self.ir_items);
        let mut retained: Vec<ItemId> = Vec::new();
        let mut retained_ir: Vec<Option<ExprRef>> = Vec::new();
        let mut wrapped: Vec<Stmt> = Vec::new();
        for (index, id) in stack_ids.into_iter().enumerate() {
            let ir = stack_ir.get(index).cloned().flatten();
            let (resistant, not_pop) = {
                let arena = self.arena.borrow();
                let item = arena.get(id);
                (
                    make_branch && is_branch_stack_resistant(item),
                    item.as_any().downcast_ref::<PopItem>().is_none(),
                )
            };
            if resistant {
                retained_ir.push(ir);
                retained.push(id);
                continue;
            }
            if not_pop {
                let expr = if let Some(expr) = ir {
                    expr
                } else {
                    let boxed = self.arena.borrow().take_or_clone(id);
                    self.convert_item_ir(boxed.as_ref(), ld, dialect)
                };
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
        let queue_boxes: Vec<crate::graph::item_arena::ItemId> =
            crate::graph::item_arena::ids_from_boxes(
                std::mem::take(&mut self.output_queue)
                    .into_iter()
                    .map(Node::into_legacy)
                    .collect(),
            );
        out.extend(self.convert_queue_ir(&queue_boxes, ld, dialect));
    }

    /// Java `addToOutput(scriptEndItem)` exit drain:
    /// with a plain (non-AVM2-special-topped) non-empty
    /// stack, queue the exit item and finish-drain so
    /// leftovers splice in ahead of the script end
    /// (bare when it discards the stack); an empty or
    /// special-topped stack appends the script end
    /// alone. Caller holds the target list checked
    /// out (`stack_set_connected_stmt`), so the
    /// finish guard passes and the returned statements
    /// append after the checked-out items on restore.
    pub(crate) fn script_end_drain_stmts(
        &mut self,
        ld: &LocalData,
        dialect: Dialect,
        item_dialect: Option<Rc<dyn GraphTargetDialect>>,
    ) -> Vec<Stmt> {
        let peek_is_avm2_special = !self.items.is_empty()
            && self.peek_ref_rc().is_some_and(|top| {
                top.as_any().downcast_ref::<ExceptionAvm2Item>().is_some()
                    || top
                        .as_any()
                        .downcast_ref::<NewActivationAvm2Item>()
                        .is_some()
            });
        if self.items.is_empty() || peek_is_avm2_special {
            return vec![Stmt::ScriptEnd(Rc::from("return;"))];
        }
        self.output_queue
            .push(Node::from_legacy(Box::new(ScriptEndItem::new(
                item_dialect,
            ))));
        let mut drained = Vec::new();
        self.finish_block_stmts(&mut drained, false, ld, dialect);
        drained
    }

    /// Converts one stack item to IR on demand (as in
    /// `pop_ir`: stack memo + generated namespaces ride
    /// along).
    fn convert_item_ir(
        &mut self,
        item: &dyn GraphTargetItem,
        ld: &LocalData,
        dialect: Dialect,
    ) -> ExprRef {
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(&mut cctx, item);
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        let dup_reads = std::mem::take(&mut cctx.report.dup_reads);
        let expr_addrs = std::mem::take(&mut cctx.report.expr_addrs);
        let expr_positions = std::mem::take(&mut cctx.report.expr_positions);
        drop(cctx);
        self.merge_harvest(dup_reads, expr_addrs, expr_positions);
        converted
    }

    /// Converts queued items to IR statements on
    /// demand (one context for the queue, as above).
    pub(crate) fn convert_queue_ir(
        &mut self,
        items: &[crate::graph::item_arena::ItemId],
        ld: &LocalData,
        dialect: Dialect,
    ) -> Vec<Stmt> {
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let rcs: Vec<crate::graph::item_arena::ItemRc> = items
            .iter()
            .map(|id| self.arena.borrow().get_rc(*id))
            .collect();
        let refs: Vec<&dyn GraphTargetItem> = rcs.iter().map(|rc| &***rc).collect();
        let stmts = crate::ir::convert::stmt::convert_list(&mut cctx, &refs);
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        let dup_reads = std::mem::take(&mut cctx.report.dup_reads);
        let expr_addrs = std::mem::take(&mut cctx.report.expr_addrs);
        let expr_positions = std::mem::take(&mut cctx.report.expr_positions);
        drop(cctx);
        self.merge_harvest(dup_reads, expr_addrs, expr_positions);
        stmts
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
