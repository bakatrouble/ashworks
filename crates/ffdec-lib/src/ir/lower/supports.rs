// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printer support predicate over the closed IR (split from `expr.rs`).

use super::super::{As2ClassMemberKind, Expr, ExprKind};

/// Whether `expr` recursively consists of kinds covered by the
/// token printer.
#[must_use]
pub fn supports(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Local { computed, .. } => computed.as_ref().is_none_or(|c| {
            !matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
                || supports(c)
        }),
        ExprKind::Binary { left, right, .. } => supports(left) && supports(right),
        ExprKind::Unary { operand, .. } => supports(operand),
        ExprKind::Temp {
            value,
            dup_src,
            dup,
            index,
            set,
            ..
        } => {
            if *set {
                value.as_ref().is_none_or(|v| supports(v))
            } else if *index == 0 && (*dup || *dup_src) {
                value.as_ref().is_none_or(|v| supports(v))
            } else {
                true
            }
        }
        ExprKind::Lit(_)
        | ExprKind::This { .. }
        | ExprKind::GetLex { .. }
        | ExprKind::Slot { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::Global
        | ExprKind::Swap
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::As2Function { .. }
        | ExprKind::As2StrictMode { .. }
        | ExprKind::Exception { .. }
        | ExprKind::Opaque { .. } => true,
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            name.as_ref().is_none_or(|v| supports(v))
                && namespace.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::Member { base, .. } => base.as_ref().is_none_or(|b| supports(b)),
        ExprKind::Index { base, index } => supports(base) && supports(index),
        ExprKind::Call { .. }
        | ExprKind::New { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::GetDefByName { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::GetVariable { .. }
        | ExprKind::SuperMember { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. } => supports_calls(expr),
        ExprKind::Assign { target, value, .. } => {
            supports(target) && value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            value.as_ref().is_none_or(|v| supports(v))
                && compound_value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            supports(cond) && supports(then_) && supports(else_)
        }
        ExprKind::Comma(items) => items.iter().all(|v| supports(v)),
        ExprKind::ArrayLit(values) => values.iter().all(|v| supports(v)),
        ExprKind::ObjectLit(pairs) => pairs
            .iter()
            .all(|p| supports(&p.name) && supports(&p.value)),
        ExprKind::ApplyType { object, params } => {
            supports(object) && params.iter().all(|v| supports(v))
        }
        ExprKind::Descendants { object, name } => supports(object) && supports(name),
        ExprKind::Next {
            index,
            obj,
            local_reg,
            ..
        } => supports(index) && supports(obj) && local_reg.as_ref().is_none_or(|l| supports(l)),
        ExprKind::HasNext { obj, index } => {
            obj.as_ref().is_none_or(|o| supports(o)) && index.as_ref().is_none_or(|i| supports(i))
        }
        ExprKind::CheckFilter { object } => supports(object),
        ExprKind::Filter { object, predicate } => supports(object) && supports(predicate),
        ExprKind::Pop(resolved, _) => resolved.as_ref().is_none_or(|v| supports(v)),
        ExprKind::As2Store { .. }
        | ExprKind::As2VarDecl { .. }
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. } => supports_as2(expr),
        ExprKind::Coerce { value, .. }
        | ExprKind::Convert { value, .. }
        | ExprKind::Delete { target: value }
        | ExprKind::IncAmt { value, .. }
        | ExprKind::Paren(value) => supports(value),
    }
}

/// AS2-only expression kinds.
fn supports_as2(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            value.as_ref().is_none_or(|v| supports(v))
                && compound_value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::As2VarDecl { name, value } => {
            supports(name) && value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::As2Class {
            name,
            extends,
            implements,
            members,
            ..
        } => {
            supports(name)
                && extends.as_ref().is_none_or(|e| supports(e))
                && implements.iter().all(|i| supports(i))
                && members.iter().all(|m| match &m.kind {
                    As2ClassMemberKind::Function(f) => supports(f),
                    As2ClassMemberKind::Var(_) => true,
                })
        }
        ExprKind::As2Interface { name, supers } => {
            supports(name) && supers.iter().all(|s| supports(s))
        }
        _ => true,
    }
}

/// Call/construct/super/variable-access kinds.
fn supports_calls(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Call { callee, args, .. } | ExprKind::New { callee, args } => {
            supports(callee) && args.iter().all(|a| supports(a))
        }
        ExprKind::CallMethod { receiver, args, .. } => {
            supports(receiver) && args.iter().all(|a| supports(a))
        }
        ExprKind::GetDefByName { name, .. }
        | ExprKind::FindProperty { name }
        | ExprKind::GetVariable { name, .. } => supports(name),
        ExprKind::SuperMember { prefix, name } => {
            prefix.as_ref().is_none_or(|p| supports(p)) && supports(name)
        }
        ExprKind::SuperCall { prefix, name, args } => {
            prefix.as_ref().is_none_or(|p| supports(p))
                && supports(name)
                && args.iter().all(|a| supports(a))
        }
        ExprKind::SuperConstruct { prefix, args } => {
            prefix.as_ref().is_none_or(|p| supports(p)) && args.iter().all(|a| supports(a))
        }
        _ => true,
    }
}
