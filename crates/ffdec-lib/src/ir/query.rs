// SPDX-License-Identifier: LGPL-3.0-or-later
//! Child/shape queries over the IR (FLEX-275 §2A).

use super::ops::{BinOp, UnOp};
use super::{Expr, ExprKind, ExprRef, Lit};

/// Immediate child expressions in print order.
#[must_use]
pub fn children(expr: &Expr) -> Vec<ExprRef> {
    let mut out: Vec<ExprRef> = Vec::new();
    let mut push = |slot: &ExprRef| out.push(slot.clone());
    match &expr.kind {
        ExprKind::Lit(_)
        | ExprKind::Global
        | ExprKind::Default
        | ExprKind::Opaque { .. }
        | ExprKind::Empty
        | ExprKind::FunctionRef { .. } => {}
        ExprKind::Local { computed, .. } => {
            if let Some(c) = computed {
                push(c);
            }
        }
        ExprKind::This { .. } | ExprKind::GetLex { .. } => {}
        ExprKind::Slot { scope, .. } => {
            if let Some(s) = scope {
                push(s);
            }
        }
        ExprKind::Member { base, .. } => {
            if let Some(b) = base {
                push(b);
            }
        }
        ExprKind::Index { base, index } => {
            push(base);
            push(index);
        }
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            push(callee);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::CallMethod { receiver, args, .. } => {
            push(receiver);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::GetDefByName { name, .. } => push(name),
        ExprKind::SuperMember { prefix, name } => {
            if let Some(p) = prefix {
                push(p);
            }
            push(name);
        }
        ExprKind::SuperCall { prefix, name, args } => {
            if let Some(p) = prefix {
                push(p);
            }
            push(name);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            if let Some(p) = prefix {
                push(p);
            }
            for arg in args {
                push(arg);
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(n) = name {
                push(n);
            }
            if let Some(n) = namespace {
                push(n);
            }
        }
        ExprKind::FindProperty { name } => push(name),
        ExprKind::Binary { left, right, .. } => {
            push(left);
            push(right);
        }
        ExprKind::Unary { operand, .. } => push(operand),
        ExprKind::Assign { target, value, .. } => {
            push(target);
            if let Some(v) = value {
                push(v);
            }
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                push(v);
            }
            if let Some(v) = compound_value {
                push(v);
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            push(cond);
            push(then_);
            push(else_);
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                push(item);
            }
        }
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => push(value),
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                push(&pair.name);
                push(&pair.value);
            }
        }
        ExprKind::Delete { target } => push(target),
        ExprKind::ApplyType { object, params } => {
            push(object);
            for param in params {
                push(param);
            }
        }
        ExprKind::Descendants { object, name } => {
            push(object);
            push(name);
        }
        ExprKind::Next {
            index,
            obj,
            local_reg,
            ..
        } => {
            push(index);
            push(obj);
            if let Some(l) = local_reg {
                push(l);
            }
        }
        ExprKind::HasNext { obj, index } => {
            if let Some(o) = obj {
                push(o);
            }
            if let Some(i) = index {
                push(i);
            }
        }
        ExprKind::CheckFilter { object } => push(object),
        ExprKind::Temp { value, .. } => {
            if let Some(v) = value {
                push(v);
            }
        }
        ExprKind::GetVariable { name, computed } => {
            push(name);
            if let Some(c) = computed {
                push(c);
            }
        }
    }
    out
}

/// Whether any child (or the node itself) has a side effect
/// (Java `hasSideEffect` overrides; calls/assignments are
/// hardcoded `true` upstream).
#[must_use]
pub fn has_side_effect(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::New { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::Assign { .. }
        | ExprKind::AssignLocal { .. }
        | ExprKind::Delete { .. } => true,
        ExprKind::Lit(_)
        | ExprKind::Global
        | ExprKind::GetLex { .. }
        | ExprKind::This { .. }
        | ExprKind::Slot { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::Opaque { .. } => false,
        _ => children(expr).iter().any(|c| has_side_effect(c)),
    }
}

/// Java `SimpleValue` fold (13 simple types tree-wide:
/// numeric/string/bool/null/undefined literals +
/// `FindProperty`; `BooleanAVM2Item` is not simple in
/// Java and is folded to `Lit::Bool` here — the only
/// consumer is `GetProperty.isCompileTime`, where the
/// distinction is unobservable in the S1 corpus).
#[must_use]
pub fn is_simple(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Lit(_) | ExprKind::FindProperty { .. })
}

/// Rendered return-type name; `None` = unbounded (Java
/// `TypeItem.UNBOUNDED` prints as no name).
#[must_use]
pub fn return_type_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Lit(lit) => Some(match lit {
            Lit::Null => "null",
            Lit::Undefined => "undefined",
            Lit::Bool(_) => "Boolean",
            Lit::Int(..) => "int",
            Lit::Number(_) | Lit::NaN => "Number",
            Lit::Float(_) => "float",
            Lit::Decimal(_) | Lit::DecimalNaN => "decimal",
            Lit::Str(_) => "String",
            Lit::Float4(_) => "Number",
        })
        .map(str::to_string),
        ExprKind::Local { ty, .. }
        | ExprKind::This { ty, .. }
        | ExprKind::GetLex { ty, .. }
        | ExprKind::Slot { ty, .. }
        | ExprKind::Member { ty, .. } => ty.as_ref().map(|t| t.as_str().to_string()),
        ExprKind::Global => Some("global".to_string()),
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Member { call_type, .. } | ExprKind::GetLex { call_type, .. } => {
                call_type.as_ref().map(|t| t.as_str().to_string())
            }
            _ => None,
        },
        ExprKind::New { callee, .. } => return_type_name(callee),
        ExprKind::Binary {
            op, left, right, ..
        } => match op {
            BinOp::Add => {
                if return_type_name(left).as_deref() == Some("String")
                    || return_type_name(right).as_deref() == Some("String")
                {
                    Some("String".to_string())
                } else {
                    Some("Number".to_string())
                }
            }
            BinOp::StringAdd => None,
            BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => Some("Number".to_string()),
            BinOp::LShift
            | BinOp::RShift
            | BinOp::URShift
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor => Some("int".to_string()),
            BinOp::Eq
            | BinOp::StrictEq
            | BinOp::Neq
            | BinOp::StrictNeq
            | BinOp::Lt
            | BinOp::Le
            | BinOp::Gt
            | BinOp::Ge
            | BinOp::And
            | BinOp::Or
            | BinOp::In
            | BinOp::InstanceOf
            | BinOp::Is => Some("Boolean".to_string()),
            BinOp::NullCoalesce => return_type_name(left),
            BinOp::As => return_type_name(right),
        },
        ExprKind::Unary { op, ty, .. } => match op {
            UnOp::Neg | UnOp::Plus => Some("Number".to_string()),
            UnOp::BitNot => Some("int".to_string()),
            UnOp::Not => Some("Boolean".to_string()),
            UnOp::TypeOf => Some("String".to_string()),
            UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec => {
                ty.as_ref().map(|t| t.as_str().to_string())
            }
        },
        ExprKind::Assign {
            value,
            compound,
            ty,
            ..
        } => match ty {
            Some(t) => Some(t.as_str().to_string()),
            None => value
                .as_ref()
                .filter(|_| compound.is_none())
                .and_then(|v| return_type_name(v)),
        },
        ExprKind::AssignLocal { ty, .. } => ty.as_ref().map(|t| t.as_str().to_string()),
        ExprKind::Conditional { then_, else_, .. } => {
            let a = return_type_name(then_);
            let b = return_type_name(else_);
            if a == b {
                a
            } else if a
                .as_deref()
                .is_some_and(|n| matches!(n, "int" | "uint" | "Number"))
                && b.as_deref()
                    .is_some_and(|n| matches!(n, "int" | "uint" | "Number"))
            {
                Some("Number".to_string())
            } else {
                Some("--UNKNOWN--".to_string())
            }
        }
        ExprKind::Comma(items) => items.last().and_then(|e| return_type_name(e)),
        ExprKind::Coerce { ty, .. } | ExprKind::Convert { ty, .. } => Some(ty.as_str().to_string()),
        ExprKind::ArrayLit(_) => Some("Array".to_string()),
        ExprKind::ObjectLit(_) => Some("Object".to_string()),
        ExprKind::Delete { .. } | ExprKind::HasNext { .. } => Some("Boolean".to_string()),
        ExprKind::Temp { value, .. } => value.as_ref().and_then(|v| return_type_name(v)),
        ExprKind::Index { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::GetDefByName { .. }
        | ExprKind::SuperMember { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::NameExpr { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::ApplyType { .. }
        | ExprKind::Descendants { .. }
        | ExprKind::Next { .. }
        | ExprKind::CheckFilter { .. }
        | ExprKind::GetVariable { .. }
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::Opaque { .. } => None,
    }
}

/// Boolean negation of an expression (Java `invert`:
/// `Not` unwraps, `&&`/`||` swap with inverted operands,
/// everything else wraps in `!`).
#[must_use]
pub fn invert(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
            ..
        } => operand.clone(),
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
            ..
        } => Expr::new(ExprKind::Binary {
            op: BinOp::Or,
            left: invert(left),
            right: invert(right),
            coerce_left: None,
            coerce_right: None,
        }),
        ExprKind::Binary {
            op: BinOp::Or,
            left,
            right,
            ..
        } => Expr::new(ExprKind::Binary {
            op: BinOp::And,
            left: invert(left),
            right: invert(right),
            coerce_left: None,
            coerce_right: None,
        }),
        _ => Expr::new(ExprKind::Unary {
            op: UnOp::Not,
            operand: expr.clone(),
            ty: None,
        }),
    }
}
