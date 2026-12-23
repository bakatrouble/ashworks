// SPDX-License-Identifier: LGPL-3.0-or-later
//! Deep body recursion for the AS2 final process
//! (AS2 boundary): function and class
//! bodies nested inside expressions (detector-built
//! `As2Class` members, assigned function values)
//! are walked with the same per-list segments as
//! block sublists (Java `Block.getSubs` reaches
//! class members and function bodies).

use std::rc::Rc;

use crate::graph::ir::final_process::as2::As2FinalCtx;
use crate::graph::ir::{ExprKind, ExprRef, Stmt};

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
            walk_opt_expr(value, level, ctx);
            walk_opt_expr(compound_value, level, ctx);
        }
        Stmt::Assign { target, value, .. } => {
            walk_expr_bodies(target, level, ctx);
            walk_opt_expr(value, level, ctx);
        }
        _ => {}
    }
}

fn walk_opt_expr(opt: &mut Option<ExprRef>, level: i32, ctx: &mut As2FinalCtx<'_>) {
    if let Some(expr) = opt {
        walk_expr_bodies(expr, level, ctx);
    }
}

fn walk_two_opt_expr(
    first: &mut Option<ExprRef>,
    second: &mut Option<ExprRef>,
    level: i32,
    ctx: &mut As2FinalCtx<'_>,
) {
    walk_opt_expr(first, level, ctx);
    walk_opt_expr(second, level, ctx);
}

fn walk_expr_bodies(expr: &mut ExprRef, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match &expr.kind {
        ExprKind::As2Function { .. } => {
            let expr_mut = Rc::make_mut(expr);
            if let ExprKind::As2Function { body, .. } = &mut expr_mut.kind {
                super::walk(body, level + 1, ctx);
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
                    walk_opt_expr(extends, level, ctx);
                    for implementation in implements {
                        walk_expr_bodies(implementation, level, ctx);
                    }
                    for member in members {
                        if let crate::graph::ir::As2ClassMemberKind::Function(function) =
                            &mut member.kind
                        {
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
        | ExprKind::Temp { .. }
        | ExprKind::As2StrictMode { .. } => {}
        ExprKind::Paren(inner) => walk_expr_bodies(inner, level, ctx),
        ExprKind::Pop(resolved, _) => {
            walk_opt_expr(resolved, level, ctx);
        }
        ExprKind::IncAmt { value, .. } => walk_expr_bodies(value, level, ctx),
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            walk_opt_expr(scope, level, ctx);
            walk_opt_expr(slot_object, level, ctx);
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            walk_opt_expr(base, level, ctx);
            walk_opt_expr(name, level, ctx);
            walk_opt_expr(namespace, level, ctx);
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
            walk_opt_expr(receiver, level, ctx);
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
        ExprKind::GetDefByName { name, .. } | ExprKind::FindProperty { name } => {
            walk_expr_bodies(name, level, ctx);
        }
        ExprKind::SuperMember { prefix, name } => {
            walk_opt_expr(prefix, level, ctx);
            walk_expr_bodies(name, level, ctx);
        }
        _ => walk_super_and_name_children(kind, level, ctx),
    }
}

fn walk_super_and_name_children(kind: &mut ExprKind, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match kind {
        ExprKind::SuperCall { prefix, name, args } => {
            walk_opt_expr(prefix, level, ctx);
            walk_expr_bodies(name, level, ctx);
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            walk_opt_expr(prefix, level, ctx);
            for arg in args {
                walk_expr_bodies(arg, level, ctx);
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            walk_opt_expr(name, level, ctx);
            walk_opt_expr(namespace, level, ctx);
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr_bodies(left, level, ctx);
            walk_expr_bodies(right, level, ctx);
        }
        ExprKind::Unary { operand, .. } => walk_expr_bodies(operand, level, ctx),
        ExprKind::Assign { target, value, .. } => {
            walk_expr_bodies(target, level, ctx);
            walk_opt_expr(value, level, ctx);
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => walk_two_opt_expr(value, compound_value, level, ctx),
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
        _ => walk_coerce_and_query_children(kind, level, ctx),
    }
}

fn walk_coerce_and_query_children(kind: &mut ExprKind, level: i32, ctx: &mut As2FinalCtx<'_>) {
    match kind {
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
            walk_opt_expr(obj, level, ctx);
            walk_opt_expr(index, level, ctx);
        }
        ExprKind::CheckFilter { object } => walk_expr_bodies(object, level, ctx),
        ExprKind::Filter { object, predicate } => {
            walk_expr_bodies(object, level, ctx);
            walk_expr_bodies(predicate, level, ctx);
        }
        ExprKind::GetVariable { name, computed } => {
            walk_expr_bodies(name, level, ctx);
            walk_opt_expr(computed, level, ctx);
        }
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            walk_opt_expr(value, level, ctx);
            walk_opt_expr(compound_value, level, ctx);
        }
        ExprKind::As2VarDecl { name, value } => {
            walk_expr_bodies(name, level, ctx);
            walk_opt_expr(value, level, ctx);
        }
        ExprKind::As2Function { .. }
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. } => {
            unreachable!("handled by caller")
        }
        _ => {}
    }
}
