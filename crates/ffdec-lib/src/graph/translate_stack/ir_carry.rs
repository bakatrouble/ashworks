// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dual-carry IR helpers for `TranslateStack` (FLEX-275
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

    /// Pushes an item with its already-built IR expression
    /// (flipped producers; FLEX-275 S3).
    pub fn push_ir(&mut self, mut item: Box<dyn GraphTargetItem>, ir: ExprRef) {
        item.base_mut().recorded_ir = Some(ir.clone());
        self.push_impl(item);
        if let Some(last) = self.ir_items.last_mut() {
            *last = Some(ir);
        }
    }

    /// Pushes an old item, converting it to IR now
    /// (flipped producers whose old construction is kept
    /// as the transitional fallback; converter state —
    /// generated namespaces — carries across pushes).
    pub fn push_auto(&mut self, item: Box<dyn GraphTargetItem>, ld: &LocalData, dialect: Dialect) {
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let ir = convert_expr(&mut cctx, item.as_ref());
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        self.push_ir(item, ir);
    }

    /// Pops the top entry as IR (flipped consumers):
    /// recorded IR when present, else converts the popped
    /// old item on demand.
    pub fn pop_ir(&mut self, ld: &LocalData, dialect: Dialect) -> Option<ExprRef> {
        let (old, ir) = self.pop_entry_impl()?;
        if let Some(ir) = ir {
            return Some(ir);
        }
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(&mut cctx, old.as_ref());
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        Some(converted)
    }

    /// Top entry as IR without consuming it (converted on
    /// demand when not recorded; each conversion mints a
    /// fresh `Rc`, so identity sharing needs `pop_ir`).
    #[must_use]
    pub fn peek_ir(&mut self, ld: &LocalData, dialect: Dialect) -> Option<ExprRef> {
        self.heal_ir_alignment();
        if let Some(Some(ir)) = self.ir_items.last() {
            return Some(ir.clone());
        }
        let top = self.items.last()?;
        let mut cctx = ConvertCtx::new(ld, dialect);
        cctx.gen_ns.clone_from(&self.ir_gen_ns);
        cctx.memo = Some(&mut self.ir_memo);
        cctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
        cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
        let converted = convert_expr(&mut cctx, top.as_ref());
        self.ir_gen_ns.clone_from(&cctx.gen_ns);
        Some(converted)
    }
}
