// SPDX-License-Identifier: LGPL-3.0-or-later
//! Nested conditional tail form (D3): IR port
//! of Java `structureNestedConditionalTail` (legacy port
//! in `graph/graph/conditional_tails.rs`): moves a
//! nested conditional join out of its branch into a
//! surrounding universal loop.

use super::cond_tails_check::{
    can_structure_nested_tail, collect_jump_addrs, replace_tail_jumps, unconditional_transfer,
};
use super::{Dialect, Expr, ExprKind, Lit, Stmt};

fn true_cond() -> Vec<crate::ir::ExprRef> {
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
#[expect(
    clippy::too_many_lines,
    reason = "Java structureNestedConditionalTail kept sequential"
)]
pub(super) fn structure_nested_conditional_tail(
    commands: &mut [Stmt],
    index: usize,
    root: &[Stmt],
    next_loop_id: &mut i64,
    dialect: Dialect,
) -> bool {
    for side in 0..2 {
        // Gate-skip rule (Java): when the other side is a
        // single if with an empty branch, keep the simpler
        // one-loop form.
        let skip_side = {
            let Stmt::If { then_, els, .. } = &commands[index] else {
                return false;
            };
            let other = if side == 0 { els } else { then_ };
            other.len() == 1
                && matches!(&other[0], Stmt::If { then_, els, .. } if then_.is_empty() || els.is_empty())
        };
        if skip_side {
            continue;
        }
        let label_positions: Vec<usize> = {
            let Stmt::If { then_, els, .. } = &commands[index] else {
                return false;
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
                    return false;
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
            if can_structure_nested_tail(root, &label_name, &prefix, dialect).is_none() {
                continue;
            }
            // Live jump addresses for replaceTailJumps
            // (the check above ran over clones/snapshot).
            let mut jumps: Vec<usize> = Vec::new();
            {
                let Stmt::If { then_, els, .. } = &commands[index] else {
                    return false;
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

            let suffix: Vec<Stmt> = {
                let Stmt::If { then_, els, .. } = &mut commands[index] else {
                    return false;
                };
                let target = if side == 0 { then_ } else { els };
                let suffix: Vec<Stmt> = target[j + 1..].to_vec();
                target.truncate(j);
                suffix
            };
            {
                let Stmt::If { then_, els, .. } = &mut commands[index] else {
                    return false;
                };
                let mut on_true = std::mem::take(then_);
                let mut on_false = std::mem::take(els);
                replace_tail_jumps(&mut on_true, &jumps, join_id);
                replace_tail_jumps(&mut on_false, &jumps, join_id);
                *then_ = on_true;
                *els = on_false;
                let other = if side == 0 { els } else { then_ };
                let needs_break = other.is_empty()
                    || !unconditional_transfer(
                        other.last().unwrap_or_else(|| panic!("{}", "checked")),
                        dialect,
                    );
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
            if !unconditional_transfer(
                body.last().unwrap_or_else(|| panic!("{}", "checked")),
                dialect,
            ) {
                body.push(make_break(skip_id));
            }
            commands[index] = Stmt::UniversalLoop {
                cond: true_cond(),
                body,
                label: None,
                loop_id: skip_id,
                line: 0,
            };
            return true;
        }
    }
    false
}
