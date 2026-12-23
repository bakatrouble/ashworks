// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop part of `propagateBreaks` on the IR
//! (step 5a): outer-loop body last-path
//! walk, universal-to-do-while conversion, and
//! for-to-while demotion when no continue remains.
//! Legacy semantics follow the former Rust port
//! (`graph/graph/propagate_loops.rs`).

use super::Stmt;
use super::propagate_breaks::as_loop_id;
use crate::graph::ir::final_process::breaks::{change_continue_to_break, fix_switch_end};
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

/// Loop-item part of `propagateBreaks` for
/// `list[index]` (Java Graph.java loop section).
pub fn propagate_loop_breaks(list: &mut Vec<Stmt>, index: usize) {
    let Some(loop_id) = as_loop_id(&list[index]) else {
        return;
    };
    // Walk the body's last-command path (loops with
    // a base body; switches have none here).
    match &mut list[index] {
        Stmt::While { body, .. }
        | Stmt::UniversalLoop { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. } => {
            propagate_outer_body_path(body, loop_id);
        }
        _ => {}
    }
    if !matches!(list[index], Stmt::For { .. }) {
        return;
    }
    // For with no continue targeting it demotes to a
    // while; init/step become surrounding statements
    // (legacy first/final commands).
    if subtree_has_continue(&list[index], loop_id) {
        return;
    }
    let (init, cond, step, body, label, line) = match &mut list[index] {
        Stmt::For {
            init,
            cond,
            step,
            body,
            label,
            line,
            ..
        } => (
            std::mem::take(init),
            cond.clone(),
            std::mem::take(step),
            std::mem::take(body),
            *label,
            *line,
        ),
        _ => return,
    };
    let mut new_body = body;
    new_body.extend(step.into_iter().map(Stmt::Expr));
    list[index] = Stmt::While {
        cond: vec![cond],
        body: new_body,
        label,
        line,
        loop_id,
    };
    for (offset, expr) in init.into_iter().enumerate() {
        list.insert(index + offset, Stmt::Expr(expr));
    }
}

/// Java todos walk over a loop body's last command
/// path (outer-loop section): inner loops get
/// continues retargeted and universal loops may
/// become do-while.
fn propagate_outer_body_path(list: &mut [Stmt], outer_loop_id: i64) {
    let Some(last_index) = list.len().checked_sub(1) else {
        return;
    };
    if as_loop_id(&list[last_index]).is_some() {
        let inner_loop_id = as_loop_id(&list[last_index]).unwrap_or(-1);
        // changeContinueToBreak over the inner loop
        // block (Java `changeContinueToBreak(Block,
        // ...)`): subs via the list form, then fix the
        // switch end when the block is a switch.
        let is_switch = matches!(list[last_index], Stmt::Switch { .. });
        for sub in list[last_index].subs_mut() {
            change_continue_to_break(sub, outer_loop_id, inner_loop_id);
        }
        if is_switch {
            fix_switch_end(&mut list[last_index]);
        }
        if matches!(list[last_index], Stmt::UniversalLoop { .. }) {
            universal_to_dowhile(&mut list[last_index], inner_loop_id);
        }
        return;
    }
    if is_block_stmt(&list[last_index]) {
        let last_is_switch = matches!(list[last_index], Stmt::Switch { .. });
        let subs = list[last_index].subs_mut();
        let sub_count = subs.len();
        for (sub_idx, sub) in subs.into_iter().enumerate() {
            if last_is_switch && sub_idx + 1 != sub_count {
                continue;
            }
            propagate_outer_body_path(sub, outer_loop_id);
        }
    }
}

/// Universal-loop to do-while conversion (Java
/// inlined phase): trailing if with a single break
/// branch. Replaces `stmt` in place on detection.
fn universal_to_dowhile(stmt: &mut Stmt, inner_loop_id: i64) {
    let (expr, label, line) = {
        let Stmt::UniversalLoop {
            body, label, line, ..
        } = &*stmt
        else {
            return;
        };
        let Some(last) = body.last() else {
            return;
        };
        let Stmt::If {
            cond, then_, els, ..
        } = last
        else {
            return;
        };
        let inverted = if els.is_empty()
            && then_.len() == 1
            && matches!(&then_[0], Stmt::Break { loop_id, .. } if *loop_id == inner_loop_id)
        {
            true
        } else if then_.is_empty()
            && els.len() == 1
            && matches!(&els[0], Stmt::Break { loop_id, .. } if *loop_id == inner_loop_id)
        {
            false
        } else {
            return;
        };
        let expr = if inverted {
            super::query::invert(cond)
        } else {
            cond.clone()
        };
        (expr, *label, *line)
    };
    let mut body = match stmt {
        Stmt::UniversalLoop { body, .. } => std::mem::take(body),
        _ => return,
    };
    body.pop();
    *stmt = Stmt::DoWhile {
        body,
        cond: vec![expr],
        label,
        line,
        loop_id: inner_loop_id,
    };
}

/// Whether the statement subtree holds a continue
/// targeting `loop_id` (legacy `getContinues`:
/// direct continues plus recursive block children;
/// statement lists only).
fn subtree_has_continue(stmt: &Stmt, loop_id: i64) -> bool {
    fn in_list(stmts: &[Stmt], loop_id: i64) -> bool {
        stmts.iter().any(|s| {
            matches!(s, Stmt::Continue { loop_id: id, .. } if *id == loop_id)
                || s.subs().iter().any(|sub| in_list(sub, loop_id))
        })
    }
    matches!(stmt, Stmt::Continue { loop_id: id, .. } if *id == loop_id)
        || stmt.subs().iter().any(|sub| in_list(sub, loop_id))
}
