//! Default immutable expression walk: every [`ExprKind`] variant,
//! explicitly, in source order.

use super::Visit;
use crate::as3::ast::{Expr, ExprKind, XmlPart};

/// Walk one expression: dispatch to the visitor's `visit_expr` is the
/// caller's job; this matches the kind and visits every child.
pub fn walk_expr<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Expr) {
    match &node.kind {
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::Error(_)
        | ExprKind::Undefined
        | ExprKind::NaN
        | ExprKind::DecimalNaN
        | ExprKind::Decimal(_)
        | ExprKind::RawText(_)
        | ExprKind::This
        | ExprKind::Super
        | ExprKind::Ident(_) => {}
        ExprKind::PseudoCall { args, .. } => {
            for arg in args {
                v.visit_expr(arg);
            }
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                v.visit_xml_part(part);
            }
        }
        ExprKind::Vector { ty, items } => {
            v.visit_type_ref(ty);
            for item in items {
                v.visit_expr(item);
            }
        }
        ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Delete(inner)
        | ExprKind::Void(inner) => v.visit_expr(inner),
        ExprKind::Coerce { expr, target } => {
            v.visit_expr(expr);
            v.visit_type_ref(target);
        }
        ExprKind::Iterator(iterator) => {
            v.visit_expr(&iterator.object);
            v.visit_expr(&iterator.index);
        }
        ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                v.visit_expr(item);
            }
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                v.visit_expr(value);
            }
        }
        ExprKind::Function(function) => v.visit_function_def(function),
        ExprKind::Qualified(qualified) => v.visit_qualified(qualified),
        ExprKind::Member { base, selector } => {
            v.visit_expr(base);
            v.visit_selector(selector);
        }
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            v.visit_expr(callee);
            for arg in args {
                v.visit_expr(arg);
            }
        }
        ExprKind::Assign { target, value, .. } => {
            v.visit_expr(target);
            v.visit_expr(value);
        }
        ExprKind::Binary { left, right, .. } => {
            v.visit_expr(left);
            v.visit_expr(right);
        }
        ExprKind::Unary { operand, .. } => v.visit_expr(operand),
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            v.visit_expr(cond);
            v.visit_expr(then_branch);
            v.visit_expr(else_branch);
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            v.visit_expr(value);
            v.visit_type_ref(ty);
        }
    }
}

/// Walk one E4X literal part.
pub fn walk_xml_part<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast XmlPart) {
    match node {
        XmlPart::Text(_) | XmlPart::Raw(_) => {}
        XmlPart::Expr(expr) => v.visit_expr(expr),
    }
}
