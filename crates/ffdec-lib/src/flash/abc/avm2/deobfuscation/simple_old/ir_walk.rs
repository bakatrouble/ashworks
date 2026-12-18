// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR carry helpers for the symbolic deobfuscation walk
//! (FLEX-275 S3).

use std::collections::HashMap;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::convert::size::COMPUTED_LIMIT;
use crate::ir::convert::{ConvertCtx, convert_expr};
use crate::ir::{Dialect, ExprRef};

/// Converts an old item with this walk stack's converter
/// state (memo, generated namespaces, production guards).
pub(super) fn convert_stack_item(
    stack: &mut TranslateStack,
    ld: &LocalData,
    item: &dyn GraphTargetItem,
) -> ExprRef {
    let mut cctx = ConvertCtx::new(ld, Dialect::As3);
    cctx.gen_ns.clone_from(&stack.ir_gen_ns);
    cctx.memo = Some(&mut stack.ir_memo);
    cctx.computed_limit = Some(COMPUTED_LIMIT);
    cctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
    let converted = convert_expr(&mut cctx, item);
    stack.ir_gen_ns.clone_from(&cctx.gen_ns);
    converted
}

/// Recorded IR for a static register value: converted
/// once and Rc-shared across getlocal substitutions.
pub(super) fn static_ir_cached(
    stack: &mut TranslateStack,
    ld: &LocalData,
    reg_id: i32,
    value: &dyn GraphTargetItem,
    cache: &mut HashMap<i32, ExprRef>,
) -> ExprRef {
    if let Some(ir) = cache.get(&reg_id) {
        return ir.clone();
    }
    let ir = convert_stack_item(stack, ld, value);
    cache.insert(reg_id, ir.clone());
    ir
}
