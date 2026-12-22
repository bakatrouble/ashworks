// SPDX-License-Identifier: LGPL-3.0-or-later
//! `structureCopiedEnumerationKey` on the IR
//! (AS2 boundary): the copied-key
//! enumeration loop shape (enumerate + true-while
//! with register-copied key assignment + drain
//! while) folds into one AS2 for-in statement.
//!
//! Register-read matching uses the recorded source
//! addresses/positions and the captured register
//! reads (Java `ActionRegisterUsage` over live
//! actions). Documented deviation: the legacy
//! custom-register-name bail (`register.name`
//! present) has no IR counterpart — the converted
//! store name is always present — so matching is by
//! register name text throughout.

use super::final_process_as2::As2FinalCtx;
use super::final_process_as2_forin_set::{
    comparison_sides, enumerate_object_at, is_null_expr, is_register_name, set_null_value_stmt,
    set_object_of_stmt, set_value_of_stmt, stmt_as_expr,
};
use super::{ExprKind, Stmt};

#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn structure_copied_enumeration_key(
    list: &mut Vec<Stmt>,
    index: usize,
    ctx: &As2FinalCtx<'_>,
) -> bool {
    if index == 0 || index + 1 >= list.len() {
        return false;
    }
    if enumerate_object_at(list, index).is_none() {
        return false;
    }
    let Some(Stmt::While {
        cond: loop_cond,
        body,
        loop_id,
        label: loop_label,
        ..
    }) = list.get(index)
    else {
        return false;
    };
    let loop_id = *loop_id;
    let loop_label = *loop_label;
    let Some(Stmt::While {
        cond: drain_cond,
        body: drain_body,
        ..
    }) = list.get(index + 1)
    else {
        return false;
    };
    let loop_expression_true =
        loop_cond.len() == 1 && matches!(loop_cond[0].kind, ExprKind::Lit(super::Lit::Bool(true)));
    if !loop_expression_true || body.len() < 4 {
        return false;
    }
    // body[0]: Push(StoreRegister(enumerated value))
    let Some(Stmt::Push {
        value: Some(store_expr),
        ..
    }) = body.first()
    else {
        return false;
    };
    let ExprKind::As2Store {
        name: store_name,
        value: store_value,
        compound_value: store_compound,
        ..
    } = &store_expr.kind
    else {
        return false;
    };
    let Some(store_value) = store_value.clone().or_else(|| store_compound.clone()) else {
        return false;
    };
    if !through_dup_enumerated(&store_value) {
        return false;
    }
    let register_name = store_name.to_string();
    // body[1]: If(Eq null) with single break true side
    let Some(Stmt::If {
        cond: end_cond,
        then_: end_true,
        els: end_false,
        ..
    }) = body.get(1)
    else {
        return false;
    };
    if !matches!(body[2], Stmt::Pop(None, _)) {
        return false;
    }
    // body[3]: set-variable/set-member assignment
    let assignment_is_set = matches!(&body[3], Stmt::Expr(e) if matches!(&e.kind, ExprKind::Assign { .. } | ExprKind::As2Store { .. })
        || matches!(&body[3], Stmt::Expr(e) if matches!(&e.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "set" || text.as_ref() == "setProperty"))));
    if !assignment_is_set {
        return false;
    }
    let drain_expression_neq = drain_cond.len() == 1
        && matches!(
            drain_cond[0].kind,
            ExprKind::Binary {
                op: super::BinOp::Neq,
                ..
            }
        );
    if !drain_expression_neq || !drain_body.is_empty() {
        return false;
    }
    if !end_false.is_empty() || end_true.len() != 1 {
        return false;
    }
    let Some(Stmt::Break {
        loop_id: break_id, ..
    }) = end_true.first()
    else {
        return false;
    };
    if *break_id != loop_id {
        return false;
    }
    if !matches!(
        end_cond.kind,
        ExprKind::Binary {
            op: super::BinOp::Eq,
            ..
        }
    ) {
        return false;
    }
    let Some((eq_left, eq_right)) = comparison_sides(end_cond) else {
        return false;
    };
    let key = if is_null_expr(&eq_left) {
        eq_right.clone()
    } else if is_null_expr(&eq_right) {
        eq_left.clone()
    } else {
        return false;
    };
    let Some(assignment_value) = set_value_of_stmt(&body[3]) else {
        return false;
    };
    let Some((drain_left, drain_right)) = comparison_sides(&drain_cond[0]) else {
        return false;
    };
    let drains_enumeration = (super::final_process_as2::is_enumerated_expr(&drain_left)
        && is_null_expr(&drain_right))
        || (super::final_process_as2::is_enumerated_expr(&drain_right)
            && is_null_expr(&drain_left));
    if !is_register_name(&key, &register_name)
        || !is_register_name(&assignment_value, &register_name)
        || !drains_enumeration
    {
        return false;
    }
    // Compound assignment bail (Java set-type
    // compound operator present on body[3]).
    if has_compound_assignment(&body[3]) {
        return false;
    }
    let store_addr = i64::from(ctx.expr_addr(store_expr));
    let Some(reads) = ctx.reads_for_store(store_addr) else {
        return false;
    };
    if reads.len() != 2 {
        return false;
    }
    let key_addr = i64::from(ctx.expr_addr(&key));
    let key_pos = ctx.expr_pos(&key);
    let assignment_addr = i64::from(ctx.expr_addr(&assignment_value));
    let assignment_pos = ctx.expr_pos(&assignment_value);
    let matches_read = |(read_addr, read_pos): &(i64, i32)| {
        (*read_addr == key_addr && *read_pos == key_pos)
            || (*read_addr == assignment_addr && *read_pos == assignment_pos)
    };
    if !reads.iter().all(matches_read) {
        return false;
    }
    let object = enumerate_object_at(list, index)
        .unwrap_or_else(|| super::Expr::new(ExprKind::Pop(None, -1)));
    let commands: Vec<Stmt> = body[4..].to_vec();
    let mut assignment_box = body[3].clone();
    set_null_value_stmt(&mut assignment_box);
    let variable = set_object_of_stmt(&assignment_box);
    let define = matches!(&assignment_box, Stmt::Expr(e) if matches!(&e.kind, ExprKind::As2Store { define: true, .. }));
    for remove_at in [index + 1, index, index - 1] {
        if remove_at < list.len() {
            list.remove(remove_at);
        }
    }
    list.insert(
        index - 1,
        Stmt::As2ForIn {
            define,
            variable,
            obj: object,
            body: commands,
            label: loop_label,
        },
    );
    true
}

fn through_dup_enumerated(expr: &super::ExprRef) -> bool {
    let mut current = expr.clone();
    loop {
        match &current.kind {
            ExprKind::Temp {
                dup: true,
                value: Some(inner),
                ..
            }
            | ExprKind::Temp {
                dup_src: true,
                value: Some(inner),
                ..
            } => current = inner.clone(),
            _ => return super::final_process_as2::is_enumerated_expr(&current),
        }
    }
}

fn has_compound_assignment(stmt: &Stmt) -> bool {
    let Some(expr) = stmt_as_expr(stmt) else {
        return false;
    };
    match &expr.kind {
        ExprKind::As2Store { compound, .. } | ExprKind::Assign { compound, .. } => {
            compound.is_some()
        }
        _ => false,
    }
}
