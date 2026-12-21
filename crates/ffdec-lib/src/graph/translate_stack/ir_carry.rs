// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dual-carry IR helpers for `TranslateStack` (
//! S3 foundation; split of `translate_stack::mod`).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::ir::convert::{ConvertCtx, convert_expr};
use crate::ir::{Dialect, ExprRef};

use super::TranslateStack;

impl TranslateStack {
    /// Heals IR alignment after direct `items` mutation
    /// (drops IR entries; reconverted on demand).
    pub fn heal_ir_alignment(&mut self) {
        if self.ir_items.len() != self.items.len() {
            self.ir_items = vec![None; self.items.len()];
        }
    }

    /// Merges taken conversion-report fields into the
    /// shared harvest (step-7 flip). Callers take the
    /// fields out of their context first (the context
    /// borrows `ir_memo` mutably during conversion).
    pub(crate) fn merge_harvest(
        &self,
        dup_reads: Vec<(i32, ExprRef)>,
        expr_addrs: std::collections::HashMap<usize, i32>,
        expr_positions: std::collections::HashMap<usize, i32>,
    ) {
        let mut harvest = self.conversion_harvest.borrow_mut();
        harvest.dup_reads.extend(dup_reads);
        harvest.expr_addrs.extend(expr_addrs);
        harvest.expr_positions.extend(expr_positions);
    }

    /// Records a recorded-IR hit's source address into
    /// the harvest (same key rules as conversion).
    pub(crate) fn record_addr_for(&self, item: &dyn GraphTargetItem, expr: &ExprRef) {
        let mut harvest = self.conversion_harvest.borrow_mut();
        let ConversionHarvest {
            expr_addrs,
            expr_positions,
            ..
        } = &mut *harvest;
        crate::ir::convert::expr_exotic::record_src_addr_to(item, expr, expr_addrs, expr_positions);
    }

    /// Pushes an item with its already-built IR expression
    /// (flipped producers;).
    pub fn push_ir(&mut self, item: crate::graph::item_arena::ItemId, ir: ExprRef) {
        crate::graph::item_arena::with_item(item, |it| {
            self.record_addr_for(it, &ir);
        });
        self.arena.borrow_mut().get_mut(item).base_mut().recorded_ir = Some(ir.clone());
        self.push(item);
        if let Some(last) = self.ir_items.last_mut() {
            *last = Some(ir);
        }
    }

    /// Pushes an old item, converting it to IR now
    /// (flipped producers whose old construction is kept
    /// as the transitional fallback; converter state —
    /// generated namespaces — carries across pushes).
    pub fn push_auto(
        &mut self,
        item: crate::graph::item_arena::ItemId,
        ld: &LocalData,
        dialect: Dialect,
    ) {
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let ir = convert_expr(&mut cctx, item);
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        let dup_reads = std::mem::take(&mut cctx.report.dup_reads);
        let expr_addrs = std::mem::take(&mut cctx.report.expr_addrs);
        let expr_positions = std::mem::take(&mut cctx.report.expr_positions);
        drop(cctx);
        self.merge_harvest(dup_reads, expr_addrs, expr_positions);
        self.push_ir(item, ir);
    }

    /// Pushes an IR-only value (step-7 flip: flipped
    /// print handlers push computation results whose
    /// only form is IR; the carrier item's recorded IR
    /// is honored by production conversion contexts).
    pub fn push_ir_only(&mut self, ir: ExprRef) {
        let mut item = crate::graph::model::ir_only_item::IrOnlyItem::new();
        item.base_mut().recorded_ir = Some(ir.clone());
        self.push(crate::graph::item_arena::alloc_current(Box::new(item)));
        if let Some(last) = self.ir_items.last_mut() {
            *last = Some(ir);
        }
    }

    /// Java `moveToStack(List)` over IR statements
    /// (step-7 counterpart of `move_nodes_to_stack`):
    /// trailing push segment values move to the stack.
    pub fn move_push_stmts_to_stack(&mut self, output: &mut Vec<crate::ir::Stmt>) {
        if !self.items.is_empty() {
            return;
        }
        let mut start = output.len();
        while start > 0 && matches!(&output[start - 1], crate::ir::Stmt::Push { .. }) {
            start -= 1;
        }
        while start < output.len() {
            let stmt = output.remove(start);
            if let crate::ir::Stmt::Push {
                value: Some(value), ..
            } = stmt
            {
                self.push_ir_only(value);
            }
        }
    }

    /// Pops the top entry as IR (flipped consumers):
    /// recorded IR when present, else converts the popped
    /// old item on demand.
    pub fn pop_ir(&mut self, ld: &LocalData, dialect: Dialect) -> Option<ExprRef> {
        let (old, ir) = self.pop_entry_impl()?;
        if let Some(ir) = ir {
            self.record_addr_for(&**crate::graph::unit_arena::must_rc(old), &ir);
            return Some(ir);
        }
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(
            &mut cctx,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(old)),
        );
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        let dup_reads = std::mem::take(&mut cctx.report.dup_reads);
        let expr_addrs = std::mem::take(&mut cctx.report.expr_addrs);
        let expr_positions = std::mem::take(&mut cctx.report.expr_positions);
        drop(cctx);
        self.merge_harvest(dup_reads, expr_addrs, expr_positions);
        Some(converted)
    }

    /// Top entry as IR without consuming it (converted on
    /// demand when not recorded; each conversion mints a
    /// fresh `Rc`, so identity sharing needs `pop_ir`).
    #[must_use]
    pub fn peek_ir(&mut self, ld: &LocalData, dialect: Dialect) -> Option<ExprRef> {
        self.heal_ir_alignment();
        if let Some(Some(ir)) = self.ir_items.last() {
            let ir = ir.clone();
            if let Some(top) = self.items.last() {
                let arena = self.arena.borrow();
                self.record_addr_for(arena.get(*top), &ir);
            }
            return Some(ir);
        }
        let top = *self.items.last()?;
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(&mut cctx, top);
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        let dup_reads = std::mem::take(&mut cctx.report.dup_reads);
        let expr_addrs = std::mem::take(&mut cctx.report.expr_addrs);
        let expr_positions = std::mem::take(&mut cctx.report.expr_positions);
        drop(cctx);
        self.merge_harvest(dup_reads, expr_addrs, expr_positions);
        Some(converted)
    }
}

/// Harvested conversion-report entries (see
/// `TranslateStack::conversion_harvest`).
#[derive(Debug, Default)]
pub struct ConversionHarvest {
    /// Dup reads served during print-time conversions.
    pub dup_reads: Vec<(i32, ExprRef)>,
    /// Source addresses by converted-expr `Rc` pointer.
    pub expr_addrs: std::collections::HashMap<usize, i32>,
    /// Source positions by converted-expr `Rc` pointer
    /// (AS2 key items).
    pub expr_positions: std::collections::HashMap<usize, i32>,
}
