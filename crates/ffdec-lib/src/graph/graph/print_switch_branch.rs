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

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_last, sl_push};
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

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

impl Graph {
    /// Switch branch section (Java inline phase of
    /// `printGraph` for >2 next parts or a switch part).
    #[allow(
        clippy::too_many_arguments,
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::expect_used,
        reason = "Java printGraph switch section kept whole"
    )]
    pub fn handle_switch_branch(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stack: &mut TranslateStack,
        _part: &GraphPartRef,
        next_parts: &[GraphPartRef],
        stop_part: &mut [GraphPartRef],
        stop_part_kind: &mut [StopPartKind],
        current_ret: &StmtList,
        ret_local: &mut StmtList,
        recursion_level: i32,
    ) {
        let line_start = cx.local_data.borrow().line_start_instruction();
        let line = line_start.as_ref().map_or(0, |item| item.get_line());
        let ld = cx.ir_ld();
        let dialect = cx.dialect();
        let Some(original_switched) = stack.pop_ir(&ld, dialect) else {
            return;
        };
        self.make_all_commands_cmd(cx, current_ret, stack);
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
        loop {
            match it {
                SwitchIt::If { cond, then_, els } => {
                    if is_lit_bool(&cond, false) && !els.is_empty() {
                        match stmt_to_it(els.last().expect("checked")) {
                            Some(next) => it = next,
                            None => break,
                        }
                    } else if is_lit_bool(&cond, true) && !then_.is_empty() {
                        match stmt_to_it(then_.last().expect("checked")) {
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
        self.make_all_commands_cmd(cx, current_ret, stack);
        let (mut switch_stmt, next, ti) = self.handle_switch(
            cx,
            original_switched,
            stack,
            stop_part,
            stop_part_kind,
            &case_values,
            &default_part,
            &case_body_parts,
            recursion_level,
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
        // No case expressions were unwound (equality arms
        // dead), so there are no other sides to report.
        let other_sides: Vec<ExprRef> = Vec::new();
        self.check_switch(
            &*cx.local_data.borrow(),
            &mut switch_stmt,
            &other_sides,
            current_ret,
        );
        sl_push(current_ret, switch_stmt);
        if let Some(next_part) = next {
            if let Some(ti_item) = ti {
                sl_push(ret_local, ti_item);
            } else {
                state.next_one_part = Some(next_part);
            }
        }
    }

    /// Checks a switch (Java `checkSwitch` hook; base no-op).
    pub fn base_check_switch(
        &self,
        _local_data: &dyn crate::flash::base_local_data::BaseLocalData,
        _switch_item: &mut Stmt,
        _other_sides: &[ExprRef],
        _output: &StmtList,
    ) {
    }
}
