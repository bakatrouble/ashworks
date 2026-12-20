// SPDX-License-Identifier: LGPL-3.0-or-later
//! Return-type queries over the IR (split of
//! `query.rs`; Java `returnType()`/`TypeItem` downcasts).

use std::rc::Rc;

use crate::graph::type_item::TypeItem;

use super::ops::{BinOp, UnOp};
use super::{Expr, ExprKind, Lit};

/// Rendered return-type name; `None` = unbounded (Java
/// `TypeItem.UNBOUNDED` prints as no name).
#[must_use]
#[expect(clippy::too_many_lines, reason = "return-type table kept whole")]
pub fn return_type_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Lit(lit) => Some(
            match lit {
                Lit::Null => "null",
                Lit::Undefined => "undefined",
                Lit::Bool(_) => "Boolean",
                Lit::Int(..) => "int",
                Lit::Number(_) | Lit::NaN | Lit::Float4(_) => "Number",
                Lit::Float(_) => "float",
                Lit::Decimal(_) | Lit::DecimalNaN => "decimal",
                Lit::Str(_) => "String",
            }
            .to_string(),
        ),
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
            | BinOp::As2And
            | BinOp::As2Or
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
        ExprKind::Pop(resolved, _) => resolved.as_ref().and_then(|v| return_type_name(v)),
        ExprKind::Paren(inner) => return_type_name(inner),
        ExprKind::IncAmt { integer, .. } => {
            Some(if *integer { "int" } else { "Number" }.to_string())
        }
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
        | ExprKind::Filter { .. }
        | ExprKind::GetVariable { .. }
        | ExprKind::Swap
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::Exception { .. }
        | ExprKind::Opaque { .. }
        | ExprKind::As2Store { .. }
        | ExprKind::As2VarDecl { .. }
        | ExprKind::As2Function { .. }
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. }
        | ExprKind::As2StrictMode { .. } => None,
    }
}

/// Whether the expression's return type is backed by a
/// Java `TypeItem` (the `return_type_is` downcast in
/// Convert/Coerce display and `type_equals` in
/// handleSetCoerce; rendered non-`TypeItem` types fail).
#[must_use]
pub fn return_type_is_type_item(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Lit(_) | ExprKind::Global | ExprKind::ArrayLit(_) | ExprKind::ObjectLit(_) => {
            return_type_name(expr).is_some()
        }
        ExprKind::Local { ty, .. }
        | ExprKind::This { ty, .. }
        | ExprKind::GetLex { ty, .. }
        | ExprKind::Slot { ty, .. }
        | ExprKind::Member { ty, .. } => ty.as_ref().is_some_and(|t| t.is_type_item),
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Member { call_type, .. } | ExprKind::GetLex { call_type, .. } => {
                call_type.as_ref().is_some_and(|t| t.is_type_item)
            }
            _ => false,
        },
        ExprKind::New { callee, .. } => return_type_is_type_item(callee),
        ExprKind::Binary {
            op, left, right, ..
        } => match op {
            BinOp::StringAdd => false,
            BinOp::NullCoalesce => return_type_is_type_item(left),
            BinOp::As => return_type_is_type_item(right),
            BinOp::Add => return_type_name(expr).is_some(),
            _ => true,
        },
        ExprKind::Unary { op, ty, .. } => match op {
            UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec => {
                ty.as_ref().is_some_and(|t| t.is_type_item)
            }
            _ => true,
        },
        ExprKind::Assign {
            ty,
            value,
            compound,
            ..
        } => match ty {
            Some(t) => t.is_type_item,
            None => {
                compound.is_none() && value.as_ref().is_some_and(|v| return_type_is_type_item(v))
            }
        },
        ExprKind::AssignLocal { ty, .. } => ty.as_ref().is_some_and(|t| t.is_type_item),
        ExprKind::Comma(items) => items.last().is_some_and(|e| return_type_is_type_item(e)),
        ExprKind::Coerce { ty, .. } | ExprKind::Convert { ty, .. } => ty.is_type_item,
        ExprKind::Conditional { .. }
        | ExprKind::Delete { .. }
        | ExprKind::HasNext { .. }
        | ExprKind::IncAmt { .. } => true,
        ExprKind::Temp { value, .. } => value.as_ref().is_some_and(|v| return_type_is_type_item(v)),
        ExprKind::Pop(resolved, _) => resolved
            .as_ref()
            .is_some_and(|v| return_type_is_type_item(v)),
        ExprKind::Paren(inner) => return_type_is_type_item(inner),
        _ => false,
    }
}

/// Identity key of a `TypeItem` (`type_eq` shape: chain
/// debug + ns; converter-internal canonical form).
#[must_use]
pub fn type_item_key(item: &TypeItem) -> Rc<str> {
    Rc::from(format!("{:?}|{:?}", item.full_type_name, item.ns).as_str())
}

/// Identity key of an existing `TypeItem` (converter
/// capture).
#[must_use]
pub fn canonical_type_key_from_item(item: &TypeItem) -> Rc<str> {
    type_item_key(item)
}

/// Canonical `TypeItem` identity key for a builtin name
/// (the expected values in Convert display checks:
/// `TypeItem.number()`/`int()`/`boolean()`/`string()`
/// and `from_name("uint"/"float"/"null")`).
#[must_use]
pub fn canonical_type_key(name: &str) -> Option<Rc<str>> {
    let item = match name {
        "Number" => TypeItem::number(),
        "int" => TypeItem::int(),
        "uint" => TypeItem::uint(),
        "Boolean" => TypeItem::boolean(),
        "String" => TypeItem::string(),
        "undefined" => TypeItem::undefined(),
        "float" | "null" => TypeItem::from_name(Some(name)),
        _ => return None,
    };
    Some(type_item_key(&item))
}

/// Identity key of an expression's return type (`Some`
/// iff `TypeItem`-backed).
#[must_use]
pub fn return_type_key(expr: &Expr) -> Option<Rc<str>> {
    if !return_type_is_type_item(expr) {
        return None;
    }
    match &expr.kind {
        ExprKind::Local { ty, .. }
        | ExprKind::This { ty, .. }
        | ExprKind::GetLex { ty, .. }
        | ExprKind::Slot { ty, .. }
        | ExprKind::Member { ty, .. } => ty.as_ref().and_then(|t| t.key.clone()),
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Member { call_type, .. } | ExprKind::GetLex { call_type, .. } => {
                call_type.as_ref().and_then(|t| t.key.clone())
            }
            _ => None,
        },
        ExprKind::New { callee, .. } => return_type_key(callee),
        ExprKind::Binary {
            op, left, right, ..
        } => match op {
            BinOp::NullCoalesce => return_type_key(left),
            BinOp::As => return_type_key(right),
            _ => canonical_type_key(return_type_name(expr).as_deref()?),
        },
        ExprKind::Unary { op, ty, .. } => match op {
            UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec => {
                ty.as_ref().and_then(|t| t.key.clone())
            }
            _ => canonical_type_key(return_type_name(expr).as_deref()?),
        },
        ExprKind::Assign {
            ty,
            value,
            compound,
            ..
        } => match ty {
            Some(t) => t.key.clone(),
            None if compound.is_none() => value.as_ref().and_then(|v| return_type_key(v)),
            None => None,
        },
        ExprKind::AssignLocal { ty, .. } => ty.as_ref().and_then(|t| t.key.clone()),
        ExprKind::Comma(items) => items.last().and_then(|e| return_type_key(e)),
        ExprKind::Coerce { ty, .. } | ExprKind::Convert { ty, .. } => ty.key.clone(),
        ExprKind::Temp { value, .. } | ExprKind::Pop(value, _) => {
            value.as_ref().and_then(|v| return_type_key(v))
        }
        ExprKind::Paren(inner) => return_type_key(inner),
        ExprKind::Lit(_)
        | ExprKind::Global
        | ExprKind::ArrayLit(_)
        | ExprKind::ObjectLit(_)
        | ExprKind::Conditional { .. }
        | ExprKind::Delete { .. }
        | ExprKind::HasNext { .. }
        | ExprKind::IncAmt { .. } => canonical_type_key(return_type_name(expr).as_deref()?),
        _ => None,
    }
}
