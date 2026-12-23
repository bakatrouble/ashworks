// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch branch of `printGraph` (split of `Graph.java`):
//! unwinding ternar/if chains into case values, then calling
//! `handleSwitch` (see `handle_switch.rs`).
//!
//! `EqualsTypeItem`/`NotEqualsTypeItem` have no ported
//! implementors yet (AVM2 items land in the flash slice), so
//! the equality-chain unwinding currently always breaks —
//! same behavior as Java until those items exist. The
//! step-7 flip therefore keeps only the reachable
//! true/false chain unwinding; the case-expression maps
//! stay empty and case values are the positional integers.

use crate::graph::switches::handle_switch::SwitchInputs;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::ir::print_arena::{StmtList, sl_last, sl_push};
use crate::graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};
use crate::graph::print::print_state::{PrintCx, PrintState};
use crate::graph::print::print_stmt_connected::make_all_commands_cmd;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::switches::handle_switch::handle_switch;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::unit_arena::must_source_rc;

fn is_lit_bool(expr: &ExprRef, value: bool) -> bool {
    matches!(expr.kind, ExprKind::Lit(Lit::Bool(b)) if b == value)
}

/// Unwind cursor: a ternar/if chain head.
enum SwitchIt {
    Expr(ExprRef),
    If {
        cond: ExprRef,
        then_: Vec<Stmt>,
        els: Vec<Stmt>,
    },
}

fn stmt_to_it(stmt: &Stmt) -> Option<SwitchIt> {
    match stmt {
        Stmt::Push {
            value: Some(value), ..
        } => Some(SwitchIt::Expr(value.clone())),
        Stmt::Expr(expr) => Some(SwitchIt::Expr(expr.clone())),
        Stmt::If {
            cond, then_, els, ..
        } => Some(SwitchIt::If {
            cond: cond.clone(),
            then_: then_.clone(),
            els: els.clone(),
        }),
        _ => None,
    }
}

fn int_expr(value: i32, line: i32) -> ExprRef {
    Expr::at(
        ExprKind::Lit(Lit::Int(value, Rc::from(value.to_string().as_str()), false)),
        line,
    )
}

/// Read-only inputs of [`handle_switch_branch`].
pub struct HandleSwitchBranchInputs<'a> {
    pub next_parts: &'a [GraphPartRef],
    pub current_ret: &'a StmtList,
    pub recursion_level: i32,
}

/// Mutable outputs of [`handle_switch_branch`].
pub struct HandleSwitchBranchOutputs<'a> {
    pub stop_part: &'a mut [GraphPartRef],
    pub stop_part_kind: &'a mut [StopPartKind],
    pub ret_local: &'a mut StmtList,
}

/// True/false chain unwinding phase of
/// [`handle_switch_branch`].
fn unwind_switch_it(mut it: SwitchIt) -> SwitchIt {
    loop {
        match &it {
            SwitchIt::If { cond, then_, els } => {
                if is_lit_bool(cond, false) && !els.is_empty() {
                    match stmt_to_it(crate::helpers::expect_last(els)) {
                        Some(next) => it = next,
                        None => break,
                    }
                } else if is_lit_bool(cond, true) && !then_.is_empty() {
                    match stmt_to_it(crate::helpers::expect_last(then_)) {
                        Some(next) => it = next,
                        None => break,
                    }
                } else {
                    break;
                }
            }
            SwitchIt::Expr(expr) => {
                if let ExprKind::Conditional { cond, then_, else_ } = &expr.kind {
                    if is_lit_bool(cond, false) {
                        it = SwitchIt::Expr(else_.clone());
                    } else if is_lit_bool(cond, true) {
                        it = SwitchIt::Expr(then_.clone());
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
    }
    it
}

pub fn handle_switch_branch(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    inputs: &HandleSwitchBranchInputs<'_>,
    outputs: &mut HandleSwitchBranchOutputs<'_>,
) {
    let next_parts = inputs.next_parts;
    let current_ret = inputs.current_ret;
    let recursion_level = inputs.recursion_level;
    let stop_part = &mut *outputs.stop_part;
    let stop_part_kind = &mut *outputs.stop_part_kind;
    let ret_local = &mut *outputs.ret_local;
    let line_start = cx.inputs.local_data.borrow().line_start_instruction();
    let line = line_start
        .as_ref()
        .map_or(0, |item| must_source_rc(*item).get_line());
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    let Some(original_switched) = stack.pop_ir(&ld.shared, &ld.state, dialect) else {
        return;
    };
    make_all_commands_cmd(graph, cx, current_ret, stack);
    let mut it: SwitchIt = SwitchIt::Expr(original_switched.clone());
    if matches!(original_switched.kind, ExprKind::Pop(..))
        && let Some(last_if) = sl_last(current_ret)
        && let Stmt::If {
            cond, then_, els, ..
        } = last_if
    {
        it = SwitchIt::If { cond, then_, els };
    }

    // True/false chain unwinding (the equality arms
    // are dead until EqualsType items exist; see the
    // module doc).
    let _it = unwind_switch_it(it);

    let default_part = next_parts[0].clone();
    let mut case_values: Vec<ExprRef> = Vec::new();
    let mut case_body_parts: Vec<GraphPartRef> = Vec::new();
    let mut additional_default_values: Vec<ExprRef> = Vec::new();
    let mut additional_default_position: i32 = -1;
    let mut pos: i32 = 0;
    for next_part in next_parts.iter().skip(1) {
        if Rc::ptr_eq(next_part, &default_part) {
            additional_default_position = i32::try_from(case_values.len()).unwrap_or(i32::MAX);
            additional_default_values.push(int_expr(pos, line));
            pos += 1;
            continue;
        }
        case_values.push(int_expr(pos, line));
        case_body_parts.push(next_part.clone());
        pos += 1;
    }
    make_all_commands_cmd(graph, cx, current_ret, stack);
    let (mut switch_stmt, next, ti) = handle_switch(
        graph,
        cx,
        original_switched,
        stack,
        &SwitchInputs {
            stop_part,
            stop_part_kind,
            case_values_map: &case_values,
            default_part: &default_part,
            case_body_parts_in: &case_body_parts,
            recursion_level,
        },
    );
    if let Stmt::Switch {
        additional_default_position: pos_field,
        additional_default_values: values_field,
        ..
    } = &mut switch_stmt
    {
        *pos_field = additional_default_position;
        *values_field = additional_default_values;
    }
    sl_push(current_ret, switch_stmt);
    if let Some(next_part) = next {
        if let Some(ti_item) = ti {
            sl_push(ret_local, ti_item);
        } else {
            state.next_one_part = Some(next_part);
        }
    }
}
