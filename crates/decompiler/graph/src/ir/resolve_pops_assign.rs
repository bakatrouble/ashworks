// SPDX-License-Identifier: LGPL-3.0-or-later
//! Mutable pop-assignment walk for IR pop
//! resolution (split of `resolve_pops` for the
//! layout limit): sets resolved values on pops by
//! discovery pointer over stmt/expr trees.

use std::collections::HashSet;
use std::rc::Rc;

use super::{ExprKind, ExprRef, Stmt};

pub(super) fn assign_pops_expr(
    expr: &mut ExprRef,
    targets: &[(usize, ExprRef)],
    seen: &mut HashSet<usize>,
) {
    // Entry memo: converted temp values form shared
    // DAGs (dup chains); unmemoized descent is
    // exponential. `seen` is per-statement.
    let ptr = Rc::as_ptr(expr).cast::<()>() as usize;
    if !seen.insert(ptr) {
        return;
    }
    match &expr.kind {
        ExprKind::Pop(None, _) => {
            if let Some((_, value)) = targets.iter().find(|(p, _)| *p == ptr) {
                let expr_mut = Rc::make_mut(expr);
                if let ExprKind::Pop(resolved, _) = &mut expr_mut.kind {
                    *resolved = Some(value.clone());
                }
            }
        }
        ExprKind::Local { .. } => {}
        _ => {
            let expr_mut = Rc::make_mut(expr);
            assign_pops_children(&mut expr_mut.kind, targets, seen);
        }
    }
}

fn assign_pops_children(
    kind: &mut ExprKind,
    targets: &[(usize, ExprRef)],
    seen: &mut HashSet<usize>,
) {
    match kind {
        ExprKind::Paren(inner) => assign_pops_expr(inner, targets, seen),
        ExprKind::Temp { value: Some(v), .. } => assign_pops_expr(v, targets, seen),
        ExprKind::Pop(Some(r), _) => assign_pops_expr(r, targets, seen),
        ExprKind::IncAmt { value, .. } => assign_pops_expr(value, targets, seen),
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            if let Some(s) = scope {
                assign_pops_expr(s, targets, seen);
            }
            if let Some(o) = slot_object {
                assign_pops_expr(o, targets, seen);
            }
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            if let Some(b) = base {
                assign_pops_expr(b, targets, seen);
            }
            if let Some(n) = name {
                assign_pops_expr(n, targets, seen);
            }
            if let Some(ns) = namespace {
                assign_pops_expr(ns, targets, seen);
            }
        }
        ExprKind::Index { base, index } => {
            assign_pops_expr(base, targets, seen);
            assign_pops_expr(index, targets, seen);
        }
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => {
            if let Some(r) = receiver {
                assign_pops_expr(r, targets, seen);
            }
            assign_pops_expr(callee, targets, seen);
            for arg in args {
                assign_pops_expr(arg, targets, seen);
            }
        }
        ExprKind::New { callee, args }
        | ExprKind::CallMethod {
            receiver: callee,
            args,
            ..
        } => {
            assign_pops_expr(callee, targets, seen);
            for arg in args {
                assign_pops_expr(arg, targets, seen);
            }
        }
        ExprKind::GetDefByName { name, .. }
        | ExprKind::FindProperty { name }
        | ExprKind::Delete { target: name }
        | ExprKind::CheckFilter { object: name } => assign_pops_expr(name, targets, seen),
        ExprKind::Filter { object, predicate } => {
            assign_pops_expr(object, targets, seen);
            assign_pops_expr(predicate, targets, seen);
        }
        ExprKind::SuperMember { prefix, name } => {
            if let Some(p) = prefix {
                assign_pops_expr(p, targets, seen);
            }
            assign_pops_expr(name, targets, seen);
        }
        _ => assign_pops_super_and_object(kind, targets, seen),
    }
}

fn assign_pops_super_and_object(
    kind: &mut ExprKind,
    targets: &[(usize, ExprRef)],
    seen: &mut HashSet<usize>,
) {
    match kind {
        ExprKind::SuperCall { prefix, name, args } => {
            if let Some(p) = prefix {
                assign_pops_expr(p, targets, seen);
            }
            assign_pops_expr(name, targets, seen);
            for arg in args {
                assign_pops_expr(arg, targets, seen);
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            if let Some(p) = prefix {
                assign_pops_expr(p, targets, seen);
            }
            for arg in args {
                assign_pops_expr(arg, targets, seen);
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(n) = name {
                assign_pops_expr(n, targets, seen);
            }
            if let Some(ns) = namespace {
                assign_pops_expr(ns, targets, seen);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            assign_pops_expr(left, targets, seen);
            assign_pops_expr(right, targets, seen);
        }
        ExprKind::Unary { operand, .. } => assign_pops_expr(operand, targets, seen),
        ExprKind::Assign { target, value, .. } => {
            assign_pops_expr(target, targets, seen);
            if let Some(v) = value {
                assign_pops_expr(v, targets, seen);
            }
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        }
        | ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                assign_pops_expr(v, targets, seen);
            }
            if let Some(v) = compound_value {
                assign_pops_expr(v, targets, seen);
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            assign_pops_expr(cond, targets, seen);
            assign_pops_expr(then_, targets, seen);
            assign_pops_expr(else_, targets, seen);
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                assign_pops_expr(item, targets, seen);
            }
        }
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                assign_pops_expr(&mut pair.name, targets, seen);
                assign_pops_expr(&mut pair.value, targets, seen);
            }
        }
        _ => assign_pops_coerce_apply_type(kind, targets, seen),
    }
}

fn assign_pops_coerce_apply_type(
    kind: &mut ExprKind,
    targets: &[(usize, ExprRef)],
    seen: &mut HashSet<usize>,
) {
    match kind {
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => {
            assign_pops_expr(value, targets, seen);
        }
        ExprKind::ApplyType { object, params } => {
            assign_pops_expr(object, targets, seen);
            for param in params {
                assign_pops_expr(param, targets, seen);
            }
        }
        ExprKind::Descendants { object, name } => {
            assign_pops_expr(object, targets, seen);
            assign_pops_expr(name, targets, seen);
        }
        ExprKind::Next { index, obj, .. } => {
            assign_pops_expr(index, targets, seen);
            assign_pops_expr(obj, targets, seen);
        }
        ExprKind::HasNext { obj, index } => {
            if let Some(o) = obj {
                assign_pops_expr(o, targets, seen);
            }
            if let Some(i) = index {
                assign_pops_expr(i, targets, seen);
            }
        }
        ExprKind::GetVariable { name, computed } => {
            assign_pops_expr(name, targets, seen);
            if let Some(c) = computed {
                assign_pops_expr(c, targets, seen);
            }
        }
        ExprKind::As2VarDecl { name, value } => {
            assign_pops_expr(name, targets, seen);
            if let Some(v) = value {
                assign_pops_expr(v, targets, seen);
            }
        }
        _ => {}
    }
}

pub(super) fn assign_pops_stmt(stmt: &mut Stmt, targets: &[(usize, ExprRef)]) {
    if targets.is_empty() {
        return;
    }
    let mut seen: HashSet<usize> = HashSet::new();
    assign_pops_stmt_kinds(stmt, targets, &mut seen);
}

fn assign_pops_stmt_kinds(
    stmt: &mut Stmt,
    targets: &[(usize, ExprRef)],
    seen: &mut HashSet<usize>,
) {
    match stmt {
        Stmt::Expr(e)
        | Stmt::Throw(e)
        | Stmt::Return(Some(e))
        | Stmt::Push { value: Some(e), .. }
        | Stmt::Pop(Some(e), _) => assign_pops_expr(e, targets, seen),
        Stmt::TempAssign { value: Some(e), .. } | Stmt::TempDecl { value: e, .. } => {
            assign_pops_expr(e, targets, seen);
        }
        Stmt::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                assign_pops_expr(v, targets, seen);
            }
            if let Some(v) = compound_value {
                assign_pops_expr(v, targets, seen);
            }
        }
        Stmt::Assign { target, value, .. } => {
            assign_pops_expr(target, targets, seen);
            if let Some(v) = value {
                assign_pops_expr(v, targets, seen);
            }
        }
        Stmt::If { cond, .. } | Stmt::ForIn { expr: cond, .. } => {
            assign_pops_expr(cond, targets, seen);
        }
        Stmt::While { cond, .. }
        | Stmt::UniversalLoop { cond, .. }
        | Stmt::DoWhile { cond, .. } => {
            for c in cond {
                assign_pops_expr(c, targets, seen);
            }
        }
        Stmt::For {
            init, cond, step, ..
        } => {
            for c in init {
                assign_pops_expr(c, targets, seen);
            }
            assign_pops_expr(cond, targets, seen);
            for c in step {
                assign_pops_expr(c, targets, seen);
            }
        }
        Stmt::Switch {
            scrutinee, cases, ..
        } => {
            assign_pops_expr(scrutinee, targets, seen);
            for case in cases {
                for v in &mut case.values {
                    assign_pops_expr(v, targets, seen);
                }
            }
        }
        Stmt::With { target, .. } => {
            assign_pops_expr(target, targets, seen);
        }
        _ => {}
    }
    for sub in stmt.subs_mut() {
        for s in sub {
            assign_pops_stmt_kinds(s, targets, seen);
        }
    }
}
