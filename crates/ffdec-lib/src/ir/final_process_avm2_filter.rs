// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filtered-enumeration conversion of
//! `AVM2Graph.checkLoop` (filtered `HasNext` branch)
//! on the IR: a `while (hasnext)` loop over a
//! `checkfilter` collection whose body only appends
//! matching elements to a target local becomes a
//! direct `target = collection..*(predicate)`
//! assignment (Java assigns the `FilterAVM2Item` to
//! the target register and drops the loop).

use std::rc::Rc;

use super::final_process_avm2::{stmt_assign_value, strip_not_coerced};
use super::final_process_avm2_equal::expr_value_equals;
use super::{Expr, ExprKind, ExprRef, Stmt};

/// Local register of an assign-local statement form.
fn assign_local_reg(stmt: &Stmt) -> Option<i32> {
    match stmt {
        Stmt::AssignLocal { reg, .. } => Some(*reg),
        Stmt::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { reg, .. } => Some(*reg),
            _ => None,
        },
        _ => None,
    }
}

/// Mutable value slot of an assign-local statement.
fn assign_local_value_mut(stmt: &mut Stmt) -> Option<&mut Option<ExprRef>> {
    match stmt {
        Stmt::AssignLocal { value, .. } => Some(value),
        Stmt::Expr(e) => match &mut Rc::make_mut(e).kind {
            ExprKind::AssignLocal { value, .. } => Some(value),
            _ => None,
        },
        _ => None,
    }
}

/// Statement to predicate expression (temp decls become
/// set-temp expressions, as in Java's comma folding).
fn predicate_expr(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => Some(e.clone()),
        Stmt::TempDecl { index, value, .. } => Some(Expr::new(ExprKind::Temp {
            index: *index,
            value: Some(value.clone()),
            dup_src: false,
            dup: false,
            set: true,
            declaration: false,
        })),
        Stmt::TempAssign { index, value } => Some(Expr::new(ExprKind::Temp {
            index: *index,
            value: value.clone(),
            dup_src: false,
            dup: false,
            set: true,
            declaration: false,
        })),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
        } => Some(Expr::new(ExprKind::AssignLocal {
            reg: *reg,
            value: value.clone(),
            compound_op: compound_op.clone(),
            compound_value: compound_value.clone(),
            ty: ty.clone(),
            hide_value: *hide_value,
            declared_ty: declared.then(|| ty.clone()).unwrap_or_default(),
        })),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
            declared,
        } => Some(Expr::new(ExprKind::Assign {
            target: target.clone(),
            value: value.clone(),
            compound: compound.clone(),
            ty: ty.clone(),
            declared_ty: declared.then(|| ty.clone()).unwrap_or_default(),
            init_property: false,
        })),
        _ => None,
    }
}

fn is_empty_temp_decl(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::TempDecl { value, .. } if matches!(value.kind, ExprKind::Empty))
        || stmt.is_empty_stmt()
}

/// Target register from the predicate if's first
/// then-statement (Java: `SetProperty` object register).
fn target_reg_of(then_: &[Stmt]) -> Option<i32> {
    let first = then_.first()?;
    let assign = match first {
        Stmt::Assign { target, .. } => Some(target.clone()),
        Stmt::Expr(e) => match &e.kind {
            ExprKind::Assign { target, .. } => Some(target.clone()),
            _ => None,
        },
        _ => None,
    }?;
    match &assign.kind {
        ExprKind::Index { base, .. } => match &base.kind {
            ExprKind::Local { reg, .. } => Some(*reg),
            _ => None,
        },
        _ => None,
    }
}

/// Try the filtered-loop conversion at `loop_index`
/// (Java `checkLoop` filtered branch). On success the
/// loop and the dead collection/index setlocals are
/// removed, the target setlocal's value becomes the
/// filter, and the index to continue scanning from is
/// returned. On any shape mismatch the list is left
/// untouched (`None`).
pub(super) fn try_convert_filtered(
    list: &mut Vec<Stmt>,
    loop_index: usize,
    hn_obj: &ExprRef,
    hn_index: &ExprRef,
) -> Option<usize> {
    let coll_reg = match &strip_not_coerced(hn_obj).kind {
        ExprKind::Local { reg, .. } => *reg,
        _ => return None,
    };
    let idx_reg = match &strip_not_coerced(hn_index).kind {
        ExprKind::Local { reg, .. } => Some(*reg),
        _ => None,
    };
    let mut body = {
        let Stmt::While { body, .. } = &mut list[loop_index] else {
            return None;
        };
        std::mem::take(body)
    };
    let restore = |list: &mut Vec<Stmt>, body: Vec<Stmt>| {
        if let Stmt::While { body: slot, .. } = &mut list[loop_index] {
            *slot = body;
        }
    };
    // Leading nextvalue assignments (temp-first aware).
    let next_value = |stmt: &Stmt| -> Option<ExprRef> {
        let raw = stmt_assign_value(stmt).or_else(|| match stmt {
            Stmt::TempDecl { value, .. } => Some(value.clone()),
            Stmt::TempAssign { value, .. } => value.clone(),
            _ => None,
        })?;
        Some(strip_not_coerced(&raw))
    };
    let mut pos = 0usize;
    while pos < body.len() {
        let matched = next_value(&body[pos]).is_some_and(|v| {
            matches!(&v.kind, ExprKind::Next { value: true, obj, index, .. }
                if expr_value_equals(obj, hn_obj) && expr_value_equals(index, hn_index))
        });
        if !matched {
            break;
        }
        pos += 1;
    }
    if pos == 0 {
        restore(list, body);
        return None;
    }
    // Predicate statements: everything up to the
    // predicate if, flattening with-bodies (temp
    // assigns may sit before the `With` statement or
    // inside it depending on printGraph's shaping).
    let mut pred_stmts: Vec<Stmt> = Vec::new();
    let mut j = pos;
    let mut if_stmt: Option<Stmt> = None;
    while j < body.len() {
        match &body[j] {
            Stmt::With {
                body: with_body, ..
            } => {
                pred_stmts.extend(with_body.iter().cloned());
                j += 1;
            }
            Stmt::If { .. } => {
                if_stmt = Some(body[j].clone());
                j += 1;
                break;
            }
            s if is_empty_temp_decl(s) => {
                j += 1;
            }
            s => {
                pred_stmts.push(s.clone());
                j += 1;
            }
        }
    }
    // An if trailing the flattened with-body counts too.
    if if_stmt.is_none() && matches!(pred_stmts.last(), Some(Stmt::If { .. })) {
        if_stmt = pred_stmts.pop();
    }
    if j < body.len() {
        restore(list, body);
        return None;
    }
    let Some(if_stmt) = if_stmt else {
        restore(list, body);
        return None;
    };
    let Stmt::If {
        cond, then_, els, ..
    } = if_stmt
    else {
        restore(list, body);
        return None;
    };
    if !els.is_empty() {
        restore(list, body);
        return None;
    }
    let Some(target_reg) = target_reg_of(&then_) else {
        restore(list, body);
        return None;
    };
    let mut pred_exprs: Vec<ExprRef> = Vec::new();
    for s in &pred_stmts {
        if is_empty_temp_decl(s) {
            continue;
        }
        let Some(e) = predicate_expr(s) else {
            restore(list, body);
            return None;
        };
        pred_exprs.push(e);
    }
    pred_exprs.push(cond);
    let predicate = if pred_exprs.len() == 1 {
        pred_exprs.pop().expect("one")
    } else {
        Expr::new(ExprKind::Comma(pred_exprs))
    };
    // Backward scan: collection checkfilter assignment,
    // target assignment, dead index assignment.
    let mut object: Option<ExprRef> = None;
    let mut target_idx: Option<usize> = None;
    let mut kill: Vec<usize> = Vec::new();
    let mut k = loop_index;
    while k > 0 {
        k -= 1;
        let stmt = &list[k];
        let Some(reg) = assign_local_reg(stmt) else {
            if matches!(
                stmt,
                Stmt::TempDecl { .. } | Stmt::TempAssign { .. } | Stmt::Push { .. }
            ) {
                continue;
            }
            break;
        };
        if reg == coll_reg && object.is_none() {
            if let Some(v) = stmt_assign_value(stmt)
                && let ExprKind::CheckFilter { object: o } = &strip_not_coerced(&v).kind
            {
                object = Some(o.clone());
                kill.push(k);
                continue;
            }
        }
        if Some(reg) == idx_reg {
            kill.push(k);
            continue;
        }
        if reg == target_reg && target_idx.is_none() {
            target_idx = Some(k);
        }
    }
    if object.is_none() || target_idx.is_none() {
        restore(list, body);
        return None;
    }
    let (object, target_idx) = (object.expect("checked"), target_idx.expect("checked"));
    let filter = Expr::new(ExprKind::Filter { object, predicate });
    if let Some(slot) = assign_local_value_mut(&mut list[target_idx]) {
        *slot = Some(filter);
    } else {
        restore(list, body);
        return None;
    }
    // Remove loop + dead setlocals (descending indices).
    let mut removals = kill;
    removals.push(loop_index);
    removals.sort_unstable();
    removals.dedup();
    let shift = removals.iter().filter(|&&r| r < target_idx).count();
    for r in removals.iter().rev() {
        list.remove(*r);
    }
    let _ = &body;
    Some(target_idx - shift + 1)
}
