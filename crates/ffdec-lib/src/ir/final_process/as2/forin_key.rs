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

use crate::ir::final_process::as2::As2FinalCtx;
use crate::ir::final_process::as2::forin_set::{
    comparison_sides, enumerate_object_at, is_null_expr, is_register_name, set_null_value_stmt,
    set_object_of_stmt, set_value_of_stmt, stmt_as_expr,
};
use crate::ir::{ExprKind, ExprRef, Stmt};

pub(super) fn structure_copied_enumeration_key(
    list: &mut Vec<Stmt>,
    index: usize,
    ctx: &As2FinalCtx<'_>,
) -> bool {
    let Some(shape) = copied_key_shape(list, index) else {
        return false;
    };
    let Some(values) = copied_key_semantics(list, index, &shape) else {
        return false;
    };
    let Some(Stmt::While { body, .. }) = list.get(index) else {
        return false;
    };
    // Compound assignment bail (Java set-type
    // compound operator present on body[3]).
    if has_compound_assignment(&body[3]) {
        return false;
    }
    if !copied_key_reads_match(ctx, &shape, &values) {
        return false;
    }
    let object = enumerate_object_at(list, index)
        .unwrap_or_else(|| crate::ir::Expr::new(ExprKind::Pop(None, -1)));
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
            label: shape.loop_label,
        },
    );
    true
}

/// Shape bundle of [`structure_copied_enumeration_key`].
struct CopiedKeyShape {
    loop_id: i64,
    loop_label: Option<i64>,
    register_name: String,
    store_expr: ExprRef,
}

/// Values bundle of [`structure_copied_enumeration_key`].
struct CopiedKeyValues {
    key: ExprRef,
    assignment_value: ExprRef,
}

/// Loop/drain/store shape validation of the copied-key
/// enumeration loop.
fn copied_key_shape(list: &[Stmt], index: usize) -> Option<CopiedKeyShape> {
    if index == 0 || index + 1 >= list.len() {
        return None;
    }
    enumerate_object_at(list, index)?;
    let Some(Stmt::While {
        cond: loop_cond,
        body,
        loop_id,
        label: loop_label,
        ..
    }) = list.get(index)
    else {
        return None;
    };
    let loop_id = *loop_id;
    let loop_label = *loop_label;
    let Some(Stmt::While { .. }) = list.get(index + 1) else {
        return None;
    };
    let loop_expression_true = loop_cond.len() == 1
        && matches!(loop_cond[0].kind, ExprKind::Lit(crate::ir::Lit::Bool(true)));
    if !loop_expression_true || body.len() < 4 {
        return None;
    }
    // body[0]: Push(StoreRegister(enumerated value))
    let Some(Stmt::Push {
        value: Some(store_expr),
        ..
    }) = body.first()
    else {
        return None;
    };
    let ExprKind::As2Store {
        name: store_name,
        value: store_value,
        compound_value: store_compound,
        ..
    } = &store_expr.kind
    else {
        return None;
    };
    let store_value = store_value.clone().or_else(|| store_compound.clone())?;
    if !through_dup_enumerated(&store_value) {
        return None;
    }
    let register_name = store_name.to_string();
    // body[1]: If(Eq null) with single break true side
    if !matches!(body.get(1), Some(Stmt::If { .. })) {
        return None;
    }
    if !matches!(body[2], Stmt::Pop(None, _)) {
        return None;
    }
    // body[3]: set-variable/set-member assignment
    if !is_set_assignment(&body[3]) {
        return None;
    }
    Some(CopiedKeyShape {
        loop_id,
        loop_label,
        register_name,
        store_expr: store_expr.clone(),
    })
}

/// Semantics validation (drain, break key, register
/// names) of the copied-key enumeration loop.
fn copied_key_semantics(
    list: &[Stmt],
    index: usize,
    shape: &CopiedKeyShape,
) -> Option<CopiedKeyValues> {
    let Some(Stmt::While { body, .. }) = list.get(index) else {
        return None;
    };
    let Some(Stmt::While {
        cond: drain_cond,
        body: drain_body,
        ..
    }) = list.get(index + 1)
    else {
        return None;
    };
    if !drain_enumerates(drain_cond) || !drain_body.is_empty() {
        return None;
    }
    let Some(Stmt::If {
        cond: end_cond,
        then_: end_true,
        els: end_false,
        ..
    }) = body.get(1)
    else {
        return None;
    };
    if !end_false.is_empty() || end_true.len() != 1 {
        return None;
    }
    let Some(Stmt::Break {
        loop_id: break_id, ..
    }) = end_true.first()
    else {
        return None;
    };
    if *break_id != shape.loop_id {
        return None;
    }
    let key = enumeration_key(end_cond)?;
    let assignment_value = set_value_of_stmt(&body[3])?;
    if !is_register_name(&key, &shape.register_name)
        || !is_register_name(&assignment_value, &shape.register_name)
    {
        return None;
    }
    Some(CopiedKeyValues {
        key,
        assignment_value,
    })
}

/// Whether the drain condition compares the enumerated
/// value against null.
fn drain_enumerates(drain_cond: &[ExprRef]) -> bool {
    let drain_expression_neq = drain_cond.len() == 1
        && matches!(
            drain_cond[0].kind,
            ExprKind::Binary {
                op: crate::ir::BinOp::Neq,
                ..
            }
        );
    if !drain_expression_neq {
        return false;
    }
    let Some((drain_left, drain_right)) = comparison_sides(&drain_cond[0]) else {
        return false;
    };
    (crate::ir::final_process::as2::is_enumerated_expr(&drain_left) && is_null_expr(&drain_right))
        || (crate::ir::final_process::as2::is_enumerated_expr(&drain_right)
            && is_null_expr(&drain_left))
}

/// Non-null side of an equality condition against null.
fn enumeration_key(end_cond: &ExprRef) -> Option<ExprRef> {
    if !matches!(
        end_cond.kind,
        ExprKind::Binary {
            op: crate::ir::BinOp::Eq,
            ..
        }
    ) {
        return None;
    }
    let (eq_left, eq_right) = comparison_sides(end_cond)?;
    if is_null_expr(&eq_left) {
        Some(eq_right.clone())
    } else if is_null_expr(&eq_right) {
        Some(eq_left.clone())
    } else {
        None
    }
}

/// Whether the statement is a set-variable/set-member
/// assignment.
fn is_set_assignment(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Expr(e) if matches!(&e.kind, ExprKind::Assign { .. } | ExprKind::As2Store { .. })
        || matches!(stmt, Stmt::Expr(e) if matches!(&e.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "set" || text.as_ref() == "setProperty"))))
}

/// Whether every recorded store read is the key read or
/// the assignment read.
fn copied_key_reads_match(
    ctx: &As2FinalCtx<'_>,
    shape: &CopiedKeyShape,
    values: &CopiedKeyValues,
) -> bool {
    let store_addr = i64::from(ctx.expr_addr(&shape.store_expr));
    let Some(reads) = ctx.reads_for_store(store_addr) else {
        return false;
    };
    if reads.len() != 2 {
        return false;
    }
    let key_addr = i64::from(ctx.expr_addr(&values.key));
    let key_pos = ctx.expr_pos(&values.key);
    let assignment_addr = i64::from(ctx.expr_addr(&values.assignment_value));
    let assignment_pos = ctx.expr_pos(&values.assignment_value);
    let matches_read = |(read_addr, read_pos): &(i64, i32)| {
        (*read_addr == key_addr && *read_pos == key_pos)
            || (*read_addr == assignment_addr && *read_pos == assignment_pos)
    };
    reads.iter().all(matches_read)
}

fn through_dup_enumerated(expr: &ExprRef) -> bool {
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
            _ => return crate::ir::final_process::as2::is_enumerated_expr(&current),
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
