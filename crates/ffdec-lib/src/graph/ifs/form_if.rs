// SPDX-License-Identifier: LGPL-3.0-or-later
//! `If` formation from branch lists (split of
//! `Graph.java` printGraph if section): short-circuit
//! preparation and condition-on-empty handling.
//! Step-7 flip onto IR statements/expressions.

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::hooks::graph_hooks_base::get_short_circuit_left_side;
use crate::graph::hooks::hooks_dispatch::get_short_circuit_right_side;
use crate::graph::hooks::hooks_dispatch::prepare_short_circuit_condition;
use crate::graph::ir::print_arena::{
    StmtList, sl_extend_plain, sl_is_empty, sl_len, sl_push, sl_snapshot, sl_take_items,
};
use crate::graph::ir::{BinOp, ExprKind, ExprRef, Lit, Stmt, UnOp};
use crate::graph::item_arena::alloc_current;
use crate::graph::loops::handle_loop::invert_cond;
use crate::graph::model::pop_item::PopItem;
use crate::graph::print::print_state::{PrintCx, is_block_stmt, is_exit_stmt, through_duplicate};
use crate::graph::print::print_stmt_connected::make_all_commands_cmd;
use crate::graph::translate_stack::TranslateStack;

/// Strip coerce wrappers (Java `getNotCoercedNoDup`:
/// duplicate items stay, coercions unwrap).
fn strip_coerce(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. } => strip_coerce(value),
        _ => expr.clone(),
    }
}

/// Not-coerced unwrap (Java `getNotCoerced`: coercions
/// and duplicate reads resolve to their values).
fn not_coerced(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. }
        | ExprKind::Temp {
            dup: true,
            value: Some(value),
            ..
        }
        | ExprKind::Temp {
            dup_src: true,
            value: Some(value),
            ..
        } => not_coerced(value),
        _ => expr.clone(),
    }
}

fn is_dup_expr(expr: &ExprRef) -> bool {
    matches!(expr.kind, ExprKind::Temp { dup: true, .. })
}

fn is_lit_bool(expr: &ExprRef, value: bool) -> bool {
    matches!(strip_coerce(expr).kind, ExprKind::Lit(Lit::Bool(b)) if b == value)
}

/// Read-only `processSubBlk` check (Java
/// `processSubBlk(block, null)`): every sub ends in a
/// push (or a nested block that does).
fn sub_blk_block(stmt: &Stmt) -> bool {
    let mut all_sub_push = true;
    let mut at_least_one = false;
    for sub in stmt.subs() {
        if sub.is_empty() {
            continue;
        }
        let mut last_pos = sub.len() - 1;
        if matches!(&sub[last_pos], Stmt::Break { .. }) && sub.len() >= 2 {
            last_pos -= 1;
        }
        let last = &sub[last_pos];
        if is_block_stmt(last) {
            if sub_blk_block(last) {
                at_least_one = true;
            } else {
                all_sub_push = false;
            }
        } else if matches!(last, Stmt::Push { .. }) {
            at_least_one = true;
        } else if !is_exit_stmt(last) {
            all_sub_push = false;
        }
    }
    all_sub_push && at_least_one
}

/// Read-only inputs of [`form_if_or_short_circuit`].
pub(crate) struct FormIfOrShortCircuitInputs<'a> {
    pub part: &'a GraphPartRef,
    pub current_ret: &'a StmtList,
    pub nps: &'a [GraphPartRef],
}

/// Mutable outputs of [`form_if_or_short_circuit`].
pub(crate) struct FormIfOrShortCircuitOutputs<'a> {
    pub expr: &'a mut ExprRef,
    pub on_true: &'a mut StmtList,
    pub on_false: &'a mut StmtList,
}

/// Short-circuit preparation bundle.
struct ShortCircuitPrep {
    condition: ExprRef,
    right_side: Option<ExprRef>,
    first_is_pop: bool,
    last_index: i32,
}

/// Swaps branches when only false is present, then
/// prepares the short-circuit condition.
fn prepare_short_circuit(
    graph: &mut GraphContext,
    current_ret: &StmtList,
    stack: &mut TranslateStack,
    expr: &mut ExprRef,
    on_true: &mut StmtList,
    on_false: &mut StmtList,
) -> ShortCircuitPrep {
    if sl_is_empty(on_true) && !sl_is_empty(on_false) {
        *expr = invert_cond(expr);
        std::mem::swap(on_true, on_false);
    }
    // Borrowed reads: snapshot-cloning the
    // branch list deep-cloned its whole subtree per if.
    let last_index = i32::try_from(sl_len(on_true)).unwrap_or(i32::MAX) - 1;
    let (right_side, first_is_pop) = {
        let borrowed = on_true.borrow();
        (
            get_short_circuit_right_side(graph, borrowed.items()),
            borrowed
                .items()
                .first()
                .is_some_and(|item| matches!(item, Stmt::Pop(..))),
        )
    };
    let mut condition = expr.clone();
    if right_side.is_some() {
        // Java passes the live currentRet list; the base
        // hook is identity (documented deviation).
        let mut snapshot = sl_snapshot(current_ret);
        condition = prepare_short_circuit_condition(graph, condition, &mut snapshot, stack);
    }
    ShortCircuitPrep {
        condition,
        right_side,
        first_is_pop,
        last_index,
    }
}

/// Whether a side matches the previous value through dups
/// (the legacy repeated-value gate keys on item output
/// positions, which IR expressions do not carry).
fn side_matches_dup(side: &ExprRef, prev_through_dup: &ExprRef) -> bool {
    is_dup_expr(side) || not_coerced(side) == *prev_through_dup
}

/// Pushes a short-circuit binary, hiding empty sides.
fn push_short_circuit_binary(
    stack: &mut TranslateStack,
    op: BinOp,
    prev_expr: ExprRef,
    right_side: ExprRef,
    hide_value: bool,
) {
    if is_lit_bool(&prev_expr, hide_value) {
        stack.push_ir_only(right_side);
    } else if is_lit_bool(&right_side, hide_value) {
        stack.push_ir_only(prev_expr);
    } else {
        let line = prev_expr.line;
        stack.push_ir_only(crate::graph::ir::Expr::at(
            ExprKind::Binary {
                op,
                left: prev_expr,
                right: right_side,
                coerce_left: None,
                coerce_right: None,
            },
            line,
        ));
    }
}

/// Arguments for [`try_short_circuit_form`].
struct FormShortCircuitInputs<'a, 'b> {
    graph: &'a mut GraphContext,
    cx: &'a mut PrintCx<'b>,
    stack: &'a mut TranslateStack,
    current_ret: &'a StmtList,
    condition: &'a ExprRef,
    right_side: Option<ExprRef>,
}

/// Short-circuit formation over the popped previous value;
/// returns the resulting `is_if` flag.
fn try_short_circuit_form(args: FormShortCircuitInputs) -> bool {
    let FormShortCircuitInputs {
        graph,
        cx,
        stack,
        current_ret,
        condition,
        right_side,
    } = args;
    let Some(right_side) = right_side else {
        return true;
    };
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    let Some(original_prev) = stack.pop_ir(&ld.shared, &ld.state, dialect) else {
        return true;
    };
    let prev_box = original_prev.clone();
    let left_side = strip_coerce(condition);
    let inverted_left_side = match &left_side.kind {
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
            ..
        } => operand.clone(),
        _ => invert_cond(&left_side),
    };
    let prev_through_dup = through_duplicate(&prev_box);
    // Take the cell's items out (Java mutates
    // the live list) instead of snapshot-clone
    // + clone-write-back; restored
    // below on paths that do not consume them.
    let mut cur_vec = Some(sl_take_items(current_ret));
    let matches_left = side_matches_dup(&left_side, &prev_through_dup);
    let matches_inverted = side_matches_dup(&inverted_left_side, &prev_through_dup);
    let mut is_if = true;
    if matches_left || matches_inverted {
        let side = if matches_left {
            left_side.clone()
        } else {
            strip_coerce(&inverted_left_side)
        };
        let mut empty: Vec<Stmt> = Vec::new();
        let cur_items = cur_vec.as_mut().unwrap_or(&mut empty);
        let prev_expr =
            get_short_circuit_left_side(graph, original_prev.clone(), &side, cur_items, stack);
        sl_extend_plain(current_ret, cur_vec.take().unwrap_or_default());
        is_if = false;
        let (op, hide_value) = if matches_left {
            (BinOp::Or, false)
        } else {
            (BinOp::And, true)
        };
        push_short_circuit_binary(stack, op, prev_expr, right_side, hide_value);
    } else if is_lit_bool(&prev_through_dup, false) {
        is_if = false;
        let inverted_left = invert_cond(&left_side);
        push_short_circuit_binary(stack, BinOp::And, inverted_left, right_side, true);
    } else if is_lit_bool(&prev_through_dup, true) {
        is_if = false;
        push_short_circuit_binary(stack, BinOp::Or, left_side.clone(), right_side, false);
    } else {
        stack.push_ir_only(original_prev);
    }
    if let Some(rest) = cur_vec.take() {
        sl_extend_plain(current_ret, rest);
    }
    is_if
}

pub(crate) fn form_if_or_short_circuit(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &FormIfOrShortCircuitInputs<'_>,
    outputs: &mut FormIfOrShortCircuitOutputs<'_>,
) {
    let part = inputs.part;
    let current_ret = inputs.current_ret;
    let nps = inputs.nps;
    let expr = &mut *outputs.expr;
    let on_true = &mut *outputs.on_true;
    let on_false = &mut *outputs.on_false;
    let line_start = cx.inputs.local_data.borrow().line_start_instruction();
    let prep = prepare_short_circuit(graph, current_ret, stack, expr, on_true, on_false);
    let ShortCircuitPrep {
        condition: short_circuit_condition,
        right_side: short_circuit_right_side,
        first_is_pop,
        last_index,
    } = prep;
    let mut is_if = true;
    if !stack.is_empty()
        && last_index >= 0
        && first_is_pop
        && (last_index == 0 || short_circuit_right_side.is_some())
    {
        if last_index > 0 {
            is_if = try_short_circuit_form(FormShortCircuitInputs {
                graph: &mut *graph,
                cx: &mut *cx,
                stack,
                current_ret,
                condition: &short_circuit_condition,
                right_side: short_circuit_right_side,
            });
        } else {
            is_if = false;
        }
    }

    if is_if {
        make_all_commands_cmd(graph, cx, current_ret, stack);
        let if_stmt = Stmt::If {
            cond: invert_cond(expr),
            then_: sl_take_items(on_true),
            els: sl_take_items(on_false),
            decision_part: Some(part.clone()),
            on_true_part: Some(nps[0].clone()),
            on_false_part: Some(nps[1].clone()),
        };
        // `process_sub_blk` with no replacement only
        // reads.
        let sub_blk = sub_blk_block(&if_stmt);
        sl_push(current_ret, if_stmt);
        if sub_blk {
            stack.push(alloc_current(Box::new(PopItem::new(
                graph.dialect.clone(),
                None,
                line_start,
            ))));
        }
    }
}
