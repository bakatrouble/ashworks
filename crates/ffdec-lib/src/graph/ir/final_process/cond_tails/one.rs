// SPDX-License-Identifier: LGPL-3.0-or-later
//! One-loop conditional tail form (D3): IR port
//! of the inline phase of Java
//! `structureSharedConditionalTails` (legacy port in
//! `graph/graph/one_loop_tail.rs`) that wraps a shared
//! suffix in a single universal loop.

use crate::graph::ir::final_process::cond_tails::check::{
    can_move_conditional_suffix, stmt_addr, unconditional_transfer,
};
use crate::graph::ir::{Dialect, Expr, ExprKind, Lit, Stmt};

fn true_cond() -> Vec<crate::graph::ir::ExprRef> {
    vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))]
}

fn make_break(loop_id: i64) -> Stmt {
    Stmt::Break {
        label: None,
        script_end_return: false,
        loop_id,
    }
}

/// One-loop form (Java inline phase of
/// `structureSharedConditionalTails`).
pub(super) fn structure_one_loop_suffix(
    commands: &mut [Stmt],
    index: usize,
    root: &[Stmt],
    next_loop_id: &mut i64,
    dialect: Dialect,
) {
    for side in 0..2 {
        match structure_one_loop_tail_side(commands, index, root, next_loop_id, dialect, side) {
            Some(true) | None => return,
            Some(false) => {}
        }
    }
}

/// One side of [`structure_one_loop_tail`]: `None`
/// aborts, `Some(true)` restructured, `Some(false)`
/// tries the next side.
fn structure_one_loop_tail_side(
    commands: &mut [Stmt],
    index: usize,
    root: &[Stmt],
    next_loop_id: &mut i64,
    dialect: Dialect,
    side: usize,
) -> Option<bool> {
    let (jump_on_true, jump_addr, jump_label) = {
        let Stmt::If { then_, els, .. } = &commands[index] else {
            return None;
        };
        let other = if side == 0 { els } else { then_ };
        if other.len() != 1 {
            return Some(false);
        }
        let Stmt::If {
            cond: _gate_cond,
            then_: gate_true,
            els: gate_false,
            ..
        } = &other[0]
        else {
            return Some(false);
        };
        let jump_on_true = gate_false.is_empty() && !gate_true.is_empty();
        let jump_on_false = gate_true.is_empty() && !gate_false.is_empty();
        if !jump_on_true && !jump_on_false {
            return Some(false);
        }
        let jumping: &Vec<Stmt> = if jump_on_true { gate_true } else { gate_false };
        let Some(last) = jumping.last() else {
            return Some(false);
        };
        let Stmt::Goto { label, body } = last else {
            return Some(false);
        };
        if body.is_some() {
            return Some(false);
        }
        (jump_on_true, stmt_addr(last), label.clone())
    };
    let label_positions: Vec<(usize, std::rc::Rc<str>)> = {
        let Stmt::If { then_, els, .. } = &commands[index] else {
            return None;
        };
        let target = if side == 0 { then_ } else { els };
        target
            .iter()
            .enumerate()
            .filter_map(|(j, item)| {
                if let Stmt::Label(label) = item
                    && j + 1 < target.len()
                {
                    Some((j, label.clone()))
                } else {
                    None
                }
            })
            .collect()
    };
    for (j, label_name) in label_positions {
        if jump_label.as_ref() != Some(&label_name) {
            continue;
        }
        let label_addr = {
            let Stmt::If { then_, els, .. } = &commands[index] else {
                return None;
            };
            let target = if side == 0 { then_ } else { els };
            stmt_addr(&target[j])
        };
        if !matches!(commands[index], Stmt::If { .. })
            || !can_move_conditional_suffix(
                root,
                &commands[index],
                label_addr,
                &label_name,
                jump_addr,
                dialect,
            )
        {
            continue;
        }
        let loop_id = *next_loop_id;
        *next_loop_id += 1;

        let suffix =
            one_loop_tail_suffix_and_gate(commands, index, side, jump_on_true, loop_id, j)?;
        let branch_clone = commands[index].clone();
        let mut body: Vec<Stmt> = vec![branch_clone];
        body.extend(suffix);
        if !unconditional_transfer(crate::helpers::expect_last(&body), dialect) {
            body.push(make_break(loop_id));
        }
        commands[index] = Stmt::UniversalLoop {
            cond: true_cond(),
            body,
            label: None,
            loop_id,
            line: 0,
        };
        return Some(true);
    }
    Some(false)
}

/// Suffix split and gate-jump removal of
/// [`structure_one_loop_tail_side`]; `None` aborts.
fn one_loop_tail_suffix_and_gate(
    commands: &mut [Stmt],
    index: usize,
    side: usize,
    jump_on_true: bool,
    loop_id: i64,
    j: usize,
) -> Option<Vec<Stmt>> {
    let suffix: Vec<Stmt> = {
        let Stmt::If { then_, els, .. } = &mut commands[index] else {
            return None;
        };
        let target = if side == 0 { then_ } else { els };
        let suffix: Vec<Stmt> = target[j + 1..].to_vec();
        target.truncate(j);
        suffix
    };
    // Remove the jump from the gate branch and
    // place the skip break (Java).
    {
        let Stmt::If { then_, els, .. } = &mut commands[index] else {
            return None;
        };
        let other = if side == 0 { els } else { then_ };
        let Stmt::If {
            cond: gate_cond,
            then_: gate_true,
            els: gate_false,
            ..
        } = &mut other[0]
        else {
            return None;
        };
        let jumping: &mut Vec<Stmt> = if jump_on_true { gate_true } else { gate_false };
        let _ = jumping.pop();
        let skip = make_break(loop_id);
        if jumping.is_empty() {
            if jump_on_true {
                let expr = gate_cond.clone();
                *gate_cond = Expr::new(ExprKind::Unary {
                    op: crate::graph::ir::UnOp::Not,
                    operand: expr,
                    ty: None,
                });
            }
            gate_true.clear();
            gate_false.clear();
            gate_true.push(skip);
        } else if jump_on_true {
            gate_false.push(skip);
        } else {
            gate_true.push(skip);
        }
    }
    Some(suffix)
}
