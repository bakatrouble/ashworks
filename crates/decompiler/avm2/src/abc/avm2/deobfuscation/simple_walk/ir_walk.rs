// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR carry helpers for the symbolic deobfuscation walk.

use std::collections::HashMap;

use ffdec_graph::ir::convert::PROD_CONVERSION_BUDGET;
use ffdec_graph::ir::convert::size::COMPUTED_LIMIT;
use ffdec_graph::ir::convert::{ConvertCtx, convert_expr};
use ffdec_graph::ir::{Dialect, ExprRef};
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::model::local_data::{RenderState, SharedContext};
use ffdec_graph::translate_stack::TranslateStack;

/// Converts an old item with this walk stack's converter
/// state (memo, generated namespaces, production guards).
pub fn convert_stack_item(
    stack: &mut TranslateStack,
    shared: &SharedContext,
    state: &RenderState,
    item: ItemId,
) -> ExprRef {
    let mut cctx = ConvertCtx::new(shared, state, Dialect::As3);
    cctx.gen_ns.clone_from(&stack.ir_gen_ns);
    cctx.memo = Some(&mut stack.ir_memo);
    cctx.computed_limit = Some(COMPUTED_LIMIT);
    cctx.budget = Some(PROD_CONVERSION_BUDGET);
    let converted = convert_expr(&mut cctx, item);
    stack.ir_gen_ns.clone_from(&cctx.gen_ns);
    converted
}

/// Recorded IR for a static register value: converted
/// once and Rc-shared across getlocal substitutions.
pub(super) fn static_ir_cached<S: std::hash::BuildHasher>(
    stack: &mut TranslateStack,
    shared: &SharedContext,
    state: &RenderState,
    reg_id: i32,
    value: ItemId,
    cache: &mut HashMap<i32, ExprRef, S>,
) -> ExprRef {
    if let Some(ir) = cache.get(&reg_id) {
        return ir.clone();
    }
    let ir = convert_stack_item(stack, shared, state, value);
    cache.insert(reg_id, ir.clone());
    ir
}
