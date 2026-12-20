// SPDX-License-Identifier: LGPL-3.0-or-later
//! Deep body recursion for the AS2 final process
//! (AS2 boundary): function and class
//! bodies nested inside expressions (detector-built
//! `As2Class` members, assigned function values)
//! are walked with the same per-list segments as
//! block sublists (Java `Block.getSubs` reaches
//! class members and function bodies).

use std::rc::Rc;

use super::final_process_as2::As2FinalCtx;
use super::{ExprKind, ExprRef, Stmt};

/// Walks function/class bodies nested in a
/// statement's direct expressions.
pub(super) fn walk_stmt_bodies(stmt: &mut Stmt, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match stmt {
        Stmt::Expr(e)
        | Stmt::Throw(e)
        | Stmt::Return(Some(e))
        | Stmt::Push { value: Some(e), .. }
        | Stmt::Pop(Some(e), _) => walk_expr_bodies(e, level, ctx),
        Stmt::TempAssign { value: Some(e), .. } | Stmt::TempDecl { value: e, .. } => {
            walk_expr_bodies(e, level, ctx);
        }
        Stmt::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(value) = value {
                walk_expr_bodies(value, level, ctx);
            }
            if let Some(value) = compound_value {
                walk_expr_bodies(value, level, ctx);
            }
        }
        Stmt::Assign { target, value, .. } => {
            walk_expr_bodies(target, level, ctx);
            if let Some(value) = value {
                walk_expr_bodies(value, level, ctx);
            }
        }
        _ => {}
    }
}

fn walk_expr_bodies(expr: &mut ExprRef, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match &expr.kind {
        ExprKind::As2Function { .. } => {
            let expr_mut = Rc::make_mut(expr);
            if let ExprKind::As2Function { body, .. } = &mut expr_mut.kind {
                super::final_process_as2::walk(body, level + 1, ctx);
            }
        }
        ExprKind::As2Class { .. } | ExprKind::As2Interface { .. } => {
            let expr_mut = Rc::make_mut(expr);
            match &mut expr_mut.kind {
                ExprKind::As2Class {
                    extends,
                    implements,
                    members,
                    ..
                } => {
                    if let Some(extends) = extends {
                        walk_expr_bodies(extends, level, ctx);
                    }
                    for implementation in implements {
                        walk_expr_bodies(implementation, level, ctx);
                    }
                    for member in members {
                        if let super::As2ClassMemberKind::Function(function) = &mut member.kind {
                            walk_expr_bodies(function, level, ctx);
                        }
                    }
                }
                ExprKind::As2Interface { supers, .. } => {
                    for sup in supers {
                        walk_expr_bodies(sup, level, ctx);
                    }
                }
                _ => unreachable!("checked above"),
            }
        }
        _ => {
            let expr_mut = Rc::make_mut(expr);
            walk_expr_children(&mut expr_mut.kind, level, ctx);
        }
    }
}

#[expect(
    clippy::match_same_arms,
    reason = "exhaustive mutable child table (symmetric optional-child arms)"
)]
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive mutable child table mirroring query::children"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "exhaustive mutable child table mirroring query::children"
)]
fn walk_expr_children(kind: &mut ExprKind, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match kind {
        ExprKind::Lit(_)
        | ExprKind::Global
        | ExprKind::Default
        | ExprKind::Exception { .. }
        | ExprKind::Opaque { .. }
        | ExprKind::Empty
        | ExprKind::Swap
        | ExprKind::This { .. }
        | ExprKind::GetLex { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::Local { .. }
        | ExprKind::Temp { .. } => {}
        ExprKind::Paren(inner) => walk_expr_bodies(inner, level, ctx),
        ExprKind::Pop(resolved, _) => {
            if let Some(r) = resolved {
                walk_expr_bodies(r, level, ctx);
            }
        }
        ExprKind::IncAmt { value, .. } => walk_expr_bodies(value, level, ctx),
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            if let Some(s) = scope {
                walk_expr_bodies(s, level, ctx);
            }
            if let Some(o) = slot_object {
                walk_expr_bodies(o, level, ctx);
            }
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            if let Some(b) = base {
                walk_expr_bodies(b, level, ctx);
            }
            if let Some(n) = name {
                walk_expr_bodies(n, level, ctx);
            }
            if let Some(ns) = namespace {
                walk_expr_bodies(ns, level, ctx);
            }
        }
        ExprKind::Index { base, index } => {
            walk_expr_bodies(base, level, ctx);
            walk_expr_bodies(index, level, ctx);
        }
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => {
            if let Some(r) = receiver {
                walk_expr_bodies(r, level, ctx);
            }
            walk_expr_bodies(callee, level, ctx);
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::New { callee, args }
        | ExprKind::CallMethod {
            receiver: callee,
            args,
            ..
        } => {
            walk_expr_bodies(callee, level, ctx);
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::GetDefByName { name, .. } => walk_expr_bodies(name, level, ctx),
        ExprKind::SuperMember { prefix, name } => {
            if let Some(p) = prefix {
                walk_expr_bodies(p, level, ctx);
            }
            walk_expr_bodies(name, level, ctx);
        }
        ExprKind::SuperCall { prefix, name, args } => {
            if let Some(p) = prefix {
                walk_expr_bodies(p, level, ctx);
            }
            walk_expr_bodies(name, level, ctx);
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            if let Some(p) = prefix {
                walk_expr_bodies(p, level, ctx);
            }
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(n) = name {
                walk_expr_bodies(n, level, ctx);
            }
            if let Some(ns) = namespace {
                walk_expr_bodies(ns, level, ctx);
            }
        }
        ExprKind::FindProperty { name } => walk_expr_bodies(name, level, ctx),
        ExprKind::Binary { left, right, .. } => {
            walk_expr_bodies(left, level, ctx);
            walk_expr_bodies(right, level, ctx);
        }
        ExprKind::Unary { operand, .. } => walk_expr_bodies(operand, level, ctx),
        ExprKind::Assign { target, value, .. } => {
            walk_expr_bodies(target, level, ctx);
            if let Some(v) = value {
                walk_expr_bodies(v, level, ctx);
            }
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                walk_expr_bodies(v, level, ctx);
            }
            if let Some(v) = compound_value {
                walk_expr_bodies(v, level, ctx);
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            walk_expr_bodies(cond, level, ctx);
            walk_expr_bodies(then_, level, ctx);
            walk_expr_bodies(else_, level, ctx);
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                walk_expr_bodies(item, level, ctx);
            }
        }
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                walk_expr_bodies(&mut pair.name, level, ctx);
                walk_expr_bodies(&mut pair.value, level, ctx);
            }
        }
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => {
            walk_expr_bodies(value, level, ctx);
        }
        ExprKind::Delete { target } => walk_expr_bodies(target, level, ctx),
        ExprKind::ApplyType { object, params } => {
            walk_expr_bodies(object, level, ctx);
            for param in params {
                walk_expr_bodies(param, level, ctx);
            }
        }
        ExprKind::Descendants { object, name } => {
            walk_expr_bodies(object, level, ctx);
            walk_expr_bodies(name, level, ctx);
        }
        ExprKind::Next { index, obj, .. } => {
            walk_expr_bodies(index, level, ctx);
            walk_expr_bodies(obj, level, ctx);
        }
        ExprKind::HasNext { obj, index } => {
            if let Some(o) = obj {
                walk_expr_bodies(o, level, ctx);
            }
            if let Some(i) = index {
                walk_expr_bodies(i, level, ctx);
            }
        }
        ExprKind::CheckFilter { object } => walk_expr_bodies(object, level, ctx),
        ExprKind::Filter { object, predicate } => {
            walk_expr_bodies(object, level, ctx);
            walk_expr_bodies(predicate, level, ctx);
        }
        ExprKind::GetVariable { name, computed } => {
            walk_expr_bodies(name, level, ctx);
            if let Some(c) = computed {
                walk_expr_bodies(c, level, ctx);
            }
        }
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                walk_expr_bodies(v, level, ctx);
            }
            if let Some(v) = compound_value {
                walk_expr_bodies(v, level, ctx);
            }
        }
        ExprKind::As2VarDecl { name, value } => {
            walk_expr_bodies(name, level, ctx);
            if let Some(v) = value {
                walk_expr_bodies(v, level, ctx);
            }
        }
        ExprKind::As2Function { .. }
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. } => {
            unreachable!("handled by caller")
        }
        ExprKind::As2StrictMode { .. } => {}
    }
}
