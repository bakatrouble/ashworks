// SPDX-License-Identifier: LGPL-3.0-or-later
//! Nested conditional tail form (D3): IR port
//! of Java `structureNestedConditionalTail` (legacy port
//! in `graph/graph/conditional_tails.rs`): moves a
//! nested conditional join out of its branch into a
//! surrounding universal loop.

use crate::graph::ir::final_process::cond_tails::check::{
    can_structure_nested_suffix, collect_jump_addrs, replace_tail_jumps, unconditional_transfer,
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

/// Nested form (Java `structureNestedConditionalTail`).
pub(super) fn structure_nested_conditional_suffix(
    commands: &mut [Stmt],
    index: usize,
    root: &[Stmt],
    next_loop_id: &mut i64,
    dialect: Dialect,
) -> bool {
    for side in 0..2 {
        match structure_nested_tail_side(commands, index, root, next_loop_id, dialect, side) {
            Some(true) => return true,
            Some(false) => {}
            None => return false,
        }
    }
    false
}

/// One side of [`structure_nested_conditional_tail`]:
/// `None` on pattern mismatch, `Some(true)` when a
/// label was structured, `Some(false)` otherwise.
fn structure_nested_tail_side(
    commands: &mut [Stmt],
    index: usize,
    root: &[Stmt],
    next_loop_id: &mut i64,
    dialect: Dialect,
    side: usize,
) -> Option<bool> {
    // Gate-skip rule (Java): when the other side is a
    // single if with an empty branch, keep the simpler
    // one-loop form.
    let skip_side = {
        let Stmt::If { then_, els, .. } = &commands[index] else {
            return None;
        };
        let other = if side == 0 { els } else { then_ };
        other.len() == 1
            && matches!(&other[0], Stmt::If { then_, els, .. } if then_.is_empty() || els.is_empty())
    };
    if skip_side {
        return Some(false);
    }
    let label_positions: Vec<usize> = {
        let Stmt::If { then_, els, .. } = &commands[index] else {
            return None;
        };
        let target = if side == 0 { then_ } else { els };
        target
            .iter()
            .enumerate()
            .filter_map(|(j, item)| {
                (j + 1 < target.len() && matches!(item, Stmt::Label(_))).then_some(j)
            })
            .collect()
    };
    for j in label_positions {
        let (label_name, prefix) = {
            let Stmt::If { then_, els, .. } = &commands[index] else {
                return None;
            };
            let target = if side == 0 { then_ } else { els };
            let other = if side == 0 { els } else { then_ };
            let Stmt::Label(label) = &target[j] else {
                continue;
            };
            let mut prefix: Vec<Stmt> = target[..j].to_vec();
            prefix.extend(other.iter().cloned());
            (label.clone(), prefix)
        };
        if can_structure_nested_suffix(root, &label_name, &prefix, dialect).is_none() {
            continue;
        }
        // Live jump addresses for replaceTailJumps
        // (the check above ran over clones/snapshot).
        let mut jumps: Vec<usize> = Vec::new();
        {
            let Stmt::If { then_, els, .. } = &commands[index] else {
                return None;
            };
            let target = if side == 0 { then_ } else { els };
            let other = if side == 0 { els } else { then_ };
            collect_jump_addrs(&target[..j], &label_name, &mut jumps);
            collect_jump_addrs(other, &label_name, &mut jumps);
        }
        let skip_id = *next_loop_id;
        *next_loop_id += 1;
        let join_id = *next_loop_id;
        *next_loop_id += 1;

        let suffix = nested_tail_suffix(commands, index, side, j)?;
        {
            let Stmt::If { then_, els, .. } = &mut commands[index] else {
                return None;
            };
            let mut on_true = std::mem::take(then_);
            let mut on_false = std::mem::take(els);
            replace_tail_jumps(&mut on_true, &jumps, join_id);
            replace_tail_jumps(&mut on_false, &jumps, join_id);
            *then_ = on_true;
            *els = on_false;
            let other = if side == 0 { els } else { then_ };
            let needs_break = other.is_empty()
                || !unconditional_transfer(crate::helpers::expect_last(other), dialect);
            if needs_break {
                other.push(make_break(skip_id));
            }
        }
        let branch_clone = commands[index].clone();
        let mut prefix_commands: Vec<Stmt> = vec![branch_clone, make_break(join_id)];
        let join_item = Stmt::UniversalLoop {
            cond: true_cond(),
            body: std::mem::take(&mut prefix_commands),
            label: None,
            loop_id: join_id,
            line: 0,
        };
        let mut body: Vec<Stmt> = vec![join_item];
        body.extend(suffix);
        if !unconditional_transfer(crate::helpers::expect_last(&body), dialect) {
            body.push(make_break(skip_id));
        }
        commands[index] = Stmt::UniversalLoop {
            cond: true_cond(),
            body,
            label: None,
            loop_id: skip_id,
            line: 0,
        };
        return Some(true);
    }
    Some(false)
}

/// Suffix split of one label position: returns the
/// statements after the label and truncates the
/// branch at it.
fn nested_tail_suffix(
    commands: &mut [Stmt],
    index: usize,
    side: usize,
    j: usize,
) -> Option<Vec<Stmt>> {
    let Stmt::If { then_, els, .. } = &mut commands[index] else {
        return None;
    };
    let target = if side == 0 { then_ } else { els };
    let suffix: Vec<Stmt> = target[j + 1..].to_vec();
    target.truncate(j);
    Some(suffix)
}
