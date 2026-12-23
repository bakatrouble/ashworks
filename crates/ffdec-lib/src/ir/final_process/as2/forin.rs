// SPDX-License-Identifier: LGPL-3.0-or-later
//! `structureForInLoops` on the IR (AS2
//! boundary): recognize enumerate-driven while/if
//! shapes and fold them into AS2 for-in statements.
//!
//! Legacy forms: `EnumerateActionItem` is a
//! `§§enumerate(obj)` call statement, the enumerated
//! value is a `§§enumeration()` call,
//! `StoreRegisterActionItem` is an `As2Store`
//! expression, register direct values are name
//! expressions, and set-type values/objects follow
//! `SetTypeActionItem` over the converted forms.

use crate::ir::final_process::as2::forin_set::{
    comparison_sides, enumerate_object_at, is_null_expr, set_null_value_stmt, set_object_of_expr,
    set_object_of_stmt, set_value_of_expr, set_value_of_stmt, store_register_name,
};
use crate::ir::final_process::as2::{As2FinalCtx, is_enumerated_expr};
use crate::ir::{ExprKind, ExprRef, Lit, Stmt};

/// Java `structureForInLoops`.
pub(super) fn structure_for_in_loops(list: &mut Vec<Stmt>, ctx: &mut As2FinalCtx<'_>) {
    let mut t: i64 = 1;
    while t < i64::try_from(list.len()).unwrap_or(i64::MAX) {
        let index = usize::try_from(t).unwrap_or(usize::MAX);
        if crate::ir::final_process::as2::forin_key::structure_copied_enumeration_key(
            list, index, ctx,
        ) {
            continue;
        }
        if let Some(next) = restructure_for_in_at(list, index, ctx) {
            t = i64::try_from(next).unwrap_or(i64::MAX);
            continue;
        }
        t += 1;
    }
}

fn body_of(item: &Stmt) -> Option<&[Stmt]> {
    match item {
        Stmt::While { body, .. } => Some(body),
        Stmt::If { then_, .. } => Some(then_),
        _ => None,
    }
}

fn extract_loop_statements(item: &mut Stmt) -> Vec<Stmt> {
    match item {
        Stmt::While { body, .. } => std::mem::take(body),
        Stmt::If { then_, .. } => std::mem::take(then_),
        _ => Vec::new(),
    }
}

/// Detection result for one list position (Java
/// locals in `structureForInLoops`).
struct Detection {
    comparison_left: ExprRef,
    comparison_right: ExprRef,
    enumerate_object: ExprRef,
    loop_id: Option<i64>,
    loop_label: Option<i64>,
    inner_if_removed: bool,
}

fn detect_for_in(list: &[Stmt], index: usize) -> Option<Detection> {
    let body = body_of(&list[index])?;
    let mut loop_id: Option<i64> = None;
    let mut loop_label: Option<i64> = None;
    let checked_condition: ExprRef;
    let mut inner_if_removed = false;
    if let Stmt::While {
        cond,
        loop_id: wid,
        label,
        ..
    } = &list[index]
    {
        checked_condition = cond.last()?.clone();
        loop_id = Some(*wid);
        loop_label = *label;
    } else {
        let Stmt::If { cond, els, .. } = &list[index] else {
            return None;
        };
        if !els.is_empty() {
            return None;
        }
        checked_condition = cond.clone();
    }
    let mut comparison: Option<(ExprRef, ExprRef)> = None;
    // Switch-shaped Eq detection (Java first block).
    if matches!(checked_condition.kind, ExprKind::Lit(Lit::Bool(true)))
        && !body.is_empty()
        && let Stmt::If {
            cond: inner_cond,
            then_: inner_true,
            els: inner_false,
            ..
        } = &body[0]
        && inner_false.is_empty()
        && !inner_true.is_empty()
        && matches!(inner_true.last(), Some(Stmt::Break { .. }))
        && let Some((left, right)) = comparison_sides(inner_cond)
        && matches!(
            inner_cond.kind,
            ExprKind::Binary {
                op: crate::ir::BinOp::Eq,
                ..
            }
        )
        && is_null_expr(&right)
        && enumerate_object_at(list, index).is_some()
        && store_register_name(&left).is_some()
    {
        inner_if_removed = true;
        comparison = Some((left, right));
    }
    if comparison.is_none()
        && matches!(
            checked_condition.kind,
            ExprKind::Binary {
                op: crate::ir::BinOp::Neq,
                ..
            }
        )
        && let Some((left, right)) = comparison_sides(&checked_condition)
        && is_null_expr(&right)
        && enumerate_object_at(list, index).is_some()
        && store_register_name(&left).is_some()
    {
        comparison = Some((left, right));
    }
    let (left, right) = comparison?;
    let object = enumerate_object_at(list, index)?;
    Some(Detection {
        comparison_left: left,
        comparison_right: right,
        enumerate_object: object,
        loop_id,
        loop_label,
        inner_if_removed,
    })
}

fn through_dup_enumerated(expr: &ExprRef) -> bool {
    let mut current = expr.clone();
    loop {
        match &current.kind {
            ExprKind::Temp {
                dup: true,
                dup_src: _,
                value: Some(inner),
                ..
            }
            | ExprKind::Temp {
                dup: _,
                dup_src: true,
                value: Some(inner),
                ..
            } => current = inner.clone(),
            _ => return is_enumerated_expr(&current),
        }
    }
}

/// Branch 1 of [`restructure_for_in_at`] (set-type first
/// body item): returns the resume index when it applies.
fn restructure_for_in_branch1(
    list: &mut Vec<Stmt>,
    index: usize,
    ctx: &As2FinalCtx<'_>,
    detection: &Detection,
    first_value_register_name: Option<&String>,
    left_store_name: Option<&String>,
    left_value_enumerated: bool,
) -> Option<usize> {
    if let (Some(reg_name), Some(store_name)) = (first_value_register_name, left_store_name)
        && reg_name == store_name
        && is_null_expr(&detection.comparison_right)
        && left_value_enumerated
    {
        let mut item_box = list.remove(index);
        let mut body = extract_loop_statements(&mut item_box);
        if detection.inner_if_removed && !body.is_empty() {
            body.remove(0);
        }
        let loop_label = if detection.loop_id.is_some() {
            detection.loop_label
        } else {
            body.push(Stmt::Break {
                label: None,
                script_end_return: false,
                loop_id: ctx.loops_len,
            });
            None
        };
        let mut sti = body.remove(0);
        set_null_value_stmt(&mut sti);
        let variable = set_object_of_stmt(&sti);
        let define = matches!(&sti, Stmt::Expr(e) if matches!(&e.kind, ExprKind::As2Store { define: true, .. }));
        let object = detection.enumerate_object.clone();
        list.insert(
            index,
            Stmt::As2ForIn {
                define,
                variable,
                obj: object,
                body,
                label: loop_label,
            },
        );
        list.remove(index - 1);
        // TemporaryItem cleanup (Java trailing block).
        let temp_index = match &detection.comparison_left.kind {
            ExprKind::As2Store {
                value: Some(value), ..
            } => match &value.kind {
                ExprKind::Temp {
                    index,
                    set: false,
                    dup: false,
                    dup_src: false,
                    ..
                } => Some(*index),
                _ => None,
            },
            _ => None,
        };
        let mut forin_index = index - 1;
        if let Some(temp_index) = temp_index
            && index >= 2
            && matches!(&list[index - 2], Stmt::TempAssign { index: i, .. } | Stmt::TempDecl { index: i, .. } if *i == temp_index)
        {
            list.remove(index - 2);
            forin_index -= 1;
        }
        return Some(forin_index + 1);
    }
    None
}

fn restructure_for_in_at(
    list: &mut Vec<Stmt>,
    index: usize,
    ctx: &As2FinalCtx<'_>,
) -> Option<usize> {
    let detection = detect_for_in(list, index)?;
    // Branch 1: set-type first body item (Java).
    let first_value_register_name = body_of(&list[index])
        .and_then(|body| body.first())
        .and_then(set_value_of_stmt)
        .and_then(|value| match &value.kind {
            ExprKind::NameExpr { text, .. } => Some(text.to_string()),
            _ => None,
        });
    let left_store_name = store_register_name(&detection.comparison_left);
    let left_value_enumerated = store_register_name(&detection.comparison_left).is_some()
        && set_value_of_expr(&detection.comparison_left)
            .is_some_and(|value| through_dup_enumerated(&value));
    if let Some(next) = restructure_for_in_branch1(
        list,
        index,
        ctx,
        &detection,
        first_value_register_name.as_ref(),
        left_store_name.as_ref(),
        left_value_enumerated,
    ) {
        return Some(next);
    }
    // Branch 2 (Java generic): checkedBody aliased.
    let mut item_box = list.remove(index);
    let mut body = extract_loop_statements(&mut item_box);
    if detection.inner_if_removed && !body.is_empty() {
        body.remove(0);
    }
    let loop_label = if detection.loop_id.is_some() {
        detection.loop_label
    } else {
        body.push(Stmt::Break {
            label: None,
            script_end_return: false,
            loop_id: ctx.loops_len,
        });
        None
    };
    list.remove(index - 1);
    let mut insert_at = index - 1;
    let mut object = detection.enumerate_object.clone();
    if let Some(set_object) = set_object_of_expr(&object) {
        list.insert(insert_at, Stmt::Expr(object.clone()));
        insert_at += 1;
        object = set_object;
    }
    let variable = set_object_of_expr(&detection.comparison_left);
    let define = matches!(
        &detection.comparison_left.kind,
        ExprKind::As2Store { define: true, .. }
    );
    list.insert(
        insert_at,
        Stmt::As2ForIn {
            define,
            variable,
            obj: object,
            body,
            label: loop_label,
        },
    );
    if insert_at + 1 < list.len()
        && matches!(&list[insert_at + 1], Stmt::Expr(e) if is_enumerated_expr(e))
    {
        list.remove(insert_at + 1);
    }
    Some(insert_at + 1)
}
