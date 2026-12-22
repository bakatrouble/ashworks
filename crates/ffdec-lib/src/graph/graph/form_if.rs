// SPDX-License-Identifier: LGPL-3.0-or-later
//! `If` formation from branch lists (split of
//! `Graph.java` printGraph if section): short-circuit
//! preparation and condition-on-empty handling.
//! Step-7 flip onto IR statements/expressions.

use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_loop::invert_cond;
use crate::graph::graph::print_state::{
    PrintCx, PrintState, is_block_stmt, is_exit_stmt, through_duplicate,
};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::item_arena::alloc_current;
use crate::graph::model::pop_item::PopItem;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{
    StmtList, sl_extend_plain, sl_is_empty, sl_len, sl_push, sl_snapshot, sl_take_items,
};
use crate::ir::{BinOp, ExprKind, ExprRef, Lit, Stmt, UnOp};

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

impl GraphContext {
    /// If/short-circuit formation (Java else-branch of the
    /// two-way section in `printGraph`).
    #[expect(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java if/short-circuit formation kept sequential"
    )]
    pub(crate) fn form_if_or_short_circuit(
        &mut self,
        cx: &mut PrintCx<'_>,
        _state: &mut PrintState,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        current_ret: &StmtList,
        expr: &mut ExprRef,
        on_true: &mut StmtList,
        on_false: &mut StmtList,
        nps: &[GraphPartRef],
    ) {
        let line_start = cx.local_data.borrow().line_start_instruction();
        let mut is_if = true;
        if sl_is_empty(on_true) && !sl_is_empty(on_false) {
            *expr = invert_cond(expr);
            std::mem::swap(on_true, on_false);
        }
        let last_index = i32::try_from(sl_len(on_true)).unwrap_or(i32::MAX) - 1;
        // Borrowed reads: snapshot-cloning the
        // branch list deep-cloned its whole subtree per if.
        let (short_circuit_right_side, first_is_pop) = {
            let borrowed = on_true.borrow();
            (
                self.get_short_circuit_right_side(borrowed.items()),
                borrowed
                    .items()
                    .first()
                    .is_some_and(|item| matches!(item, Stmt::Pop(..))),
            )
        };
        let mut short_circuit_condition = expr.clone();
        if short_circuit_right_side.is_some() {
            // Java passes the live currentRet list; the base
            // hook is identity (documented deviation).
            let mut snapshot = sl_snapshot(current_ret);
            short_circuit_condition =
                self.prepare_short_circuit_condition(short_circuit_condition, &mut snapshot, stack);
        }
        if !stack.is_empty()
            && last_index >= 0
            && first_is_pop
            && (last_index == 0 || short_circuit_right_side.is_some())
        {
            if last_index > 0 {
                if let Some(right_side) = short_circuit_right_side {
                    let ld = cx.ir_ld();
                    let dialect = cx.dialect();
                    if let Some(original_prev) = stack.pop_ir(&ld, dialect) {
                        let prev_box = original_prev.clone();
                        let left_side = strip_coerce(&short_circuit_condition);
                        let inverted_left_side = match &left_side.kind {
                            ExprKind::Unary {
                                op: UnOp::Not,
                                operand,
                                ..
                            } => operand.clone(),
                            _ => invert_cond(&left_side),
                        };
                        // The legacy repeated-value gate keys
                        // on item output positions, which IR
                        // expressions do not carry; it never
                        // fires in the flip (dual-runs judge).
                        let can_match_repeated = false;
                        let prev_through_dup = through_duplicate(&prev_box);
                        let identical = |a: &ExprRef, b: &ExprRef| a == b;
                        // Take the cell's items out (Java mutates
                        // the live list) instead of snapshot-clone
                        // + clone-write-back; restored
                        // below on paths that do not consume them.
                        let mut cur_vec = Some(sl_take_items(current_ret));
                        let matches_left = is_dup_expr(&left_side)
                            || identical(&not_coerced(&left_side), &prev_through_dup)
                            || (can_match_repeated && not_coerced(&left_side) == prev_through_dup);
                        let matches_inverted = is_dup_expr(&inverted_left_side)
                            || identical(&not_coerced(&inverted_left_side), &prev_through_dup)
                            || (can_match_repeated
                                && not_coerced(&inverted_left_side) == prev_through_dup);
                        let hide_empty_true_false = true;
                        let push_binary =
                            |stack: &mut TranslateStack,
                             op: BinOp,
                             left: ExprRef,
                             right: ExprRef| {
                                let line = left.line;
                                stack.push_ir_only(crate::ir::Expr::at(
                                    ExprKind::Binary {
                                        op,
                                        left,
                                        right,
                                        coerce_left: None,
                                        coerce_right: None,
                                    },
                                    line,
                                ));
                            };
                        if matches_left {
                            let mut empty: Vec<Stmt> = Vec::new();
                            let cur_items = cur_vec.as_mut().unwrap_or(&mut empty);
                            let prev_expr = self.get_short_circuit_left_side(
                                original_prev.clone(),
                                &left_side,
                                cur_items,
                                stack,
                            );
                            sl_extend_plain(current_ret, cur_vec.take().unwrap_or_default());
                            is_if = false;
                            if hide_empty_true_false && is_lit_bool(&prev_expr, false) {
                                stack.push_ir_only(right_side);
                            } else if hide_empty_true_false && is_lit_bool(&right_side, false) {
                                stack.push_ir_only(prev_expr);
                            } else {
                                push_binary(stack, BinOp::Or, prev_expr, right_side);
                            }
                        } else if matches_inverted {
                            let inverted_no_dup = strip_coerce(&inverted_left_side);
                            let mut empty: Vec<Stmt> = Vec::new();
                            let cur_items = cur_vec.as_mut().unwrap_or(&mut empty);
                            let prev_expr = self.get_short_circuit_left_side(
                                original_prev.clone(),
                                &inverted_no_dup,
                                cur_items,
                                stack,
                            );
                            sl_extend_plain(current_ret, cur_vec.take().unwrap_or_default());
                            is_if = false;
                            if hide_empty_true_false && is_lit_bool(&prev_expr, true) {
                                stack.push_ir_only(right_side);
                            } else if hide_empty_true_false && is_lit_bool(&right_side, true) {
                                stack.push_ir_only(prev_expr);
                            } else {
                                push_binary(stack, BinOp::And, prev_expr, right_side);
                            }
                        } else if is_lit_bool(&prev_through_dup, false) {
                            is_if = false;
                            let inverted_left = invert_cond(&left_side);
                            if hide_empty_true_false && is_lit_bool(&inverted_left, true) {
                                stack.push_ir_only(right_side);
                            } else if hide_empty_true_false && is_lit_bool(&right_side, true) {
                                stack.push_ir_only(inverted_left);
                            } else {
                                push_binary(stack, BinOp::And, inverted_left, right_side);
                            }
                        } else if is_lit_bool(&prev_through_dup, true) {
                            is_if = false;
                            if hide_empty_true_false && is_lit_bool(&left_side, false) {
                                stack.push_ir_only(right_side);
                            } else if hide_empty_true_false && is_lit_bool(&right_side, false) {
                                stack.push_ir_only(left_side.clone());
                            } else {
                                push_binary(stack, BinOp::Or, left_side.clone(), right_side);
                            }
                        } else {
                            stack.push_ir_only(original_prev);
                        }
                        if let Some(rest) = cur_vec.take() {
                            sl_extend_plain(current_ret, rest);
                        }
                    }
                }
            } else {
                is_if = false;
            }
        }

        if is_if {
            self.make_all_commands_cmd(cx, current_ret, stack);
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
                    self.dialect.clone(),
                    None,
                    line_start,
                ))));
            }
        }
    }
}
