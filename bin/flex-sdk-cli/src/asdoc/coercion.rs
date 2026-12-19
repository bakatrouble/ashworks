//! Implicit-coercion diagnostics from constant evaluation
//! (`Context.coerce`, `Context.java:765-791`; see
//! `constdefault` / `paramdefault` module docs).

use std::collections::HashMap;

use asc_frontend::ast::{BinOp, Expr, ExprKind, SelectorKind, TypeRef, UnOp, XmlPart};

use crate::asdoc::constdefault::{LitTy, const_value};

/// Static operand type as the reference's evaluator sees it
/// (`ConstantEvaluator` operand `TypeInfo`s): folded constants,
/// literal kinds, and declared types of locals / own-class
/// members. `None` when not statically known (calls, unknown
/// names, non-folded compound expressions).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StaticTy {
    Str,
    Bool,
    Int,
    Double,
    Null,
    Array,
    Object,
    Function,
    Xml,
    Vector,
    Other(String),
}

impl StaticTy {
    fn name(&self) -> String {
        match self {
            StaticTy::Str => "String".to_string(),
            StaticTy::Bool => "Boolean".to_string(),
            StaticTy::Int => "int".to_string(),
            StaticTy::Double => "Number".to_string(),
            StaticTy::Null => "Null".to_string(),
            StaticTy::Array => "Array".to_string(),
            StaticTy::Object => "Object".to_string(),
            StaticTy::Function => "Function".to_string(),
            StaticTy::Xml => "XML".to_string(),
            StaticTy::Vector => "Vector".to_string(),
            StaticTy::Other(name) => name.clone(),
        }
    }

    fn is_numeric(&self) -> bool {
        matches!(self, StaticTy::Int | StaticTy::Double)
    }

    fn from_lit(ty: LitTy) -> Self {
        match ty {
            LitTy::Str => StaticTy::Str,
            LitTy::Int => StaticTy::Int,
            LitTy::Double => StaticTy::Double,
            LitTy::Bool => StaticTy::Bool,
            LitTy::Null => StaticTy::Null,
        }
    }
}

pub(crate) fn operand_ty(
    expr: &Expr,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
) -> Option<StaticTy> {
    if let Some(cv) = const_value(expr) {
        return Some(StaticTy::from_lit(cv));
    }
    match &expr.kind {
        ExprKind::Array(_) => Some(StaticTy::Array),
        ExprKind::Object(_) => Some(StaticTy::Object),
        ExprKind::Function(_) => Some(StaticTy::Function),
        ExprKind::Xml { .. } => Some(StaticTy::Xml),
        ExprKind::Vector { .. } => Some(StaticTy::Vector),
        ExprKind::Regex { .. } => Some(StaticTy::Other("RegExp".to_string())),
        ExprKind::Paren(items) => items
            .last()
            .and_then(|inner| operand_ty(inner, locals, members)),
        ExprKind::Ident(name) => locals
            .get(name.as_str())
            .or_else(|| members.and_then(|members| members.get(name.as_str())))
            .and_then(|q| leaf_static_ty(q)),
        _ => None,
    }
}

fn leaf_static_ty(qualified: &str) -> Option<StaticTy> {
    let leaf = qualified
        .rsplit('.')
        .next()
        .unwrap_or(qualified)
        .trim_end_matches('?');
    match leaf {
        "String" => Some(StaticTy::Str),
        "Boolean" => Some(StaticTy::Bool),
        "int" | "uint" => Some(StaticTy::Int),
        "Number" => Some(StaticTy::Double),
        "Array" => Some(StaticTy::Array),
        "Object" => Some(StaticTy::Object),
        "Function" => Some(StaticTy::Function),
        "XML" => Some(StaticTy::Xml),
        "Vector" => Some(StaticTy::Vector),
        "*" | "" => None,
        other => Some(StaticTy::Other(other.to_string())),
    }
}

/// Operand coercion diagnostics for an evaluated expression,
/// in evaluation order (`ConstantEvaluator` binary/unary
/// evaluation, `Context.coerce` at `Context.java:765-791`):
/// arithmetic/bitwise operators coerce both operands to
/// `Number`; comparisons report incompatible operand pairs
/// (`ConstantEvaluator.java:1598-1651`).
pub(crate) fn operand_coercions(
    expr: &Expr,
    src: &str,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    collect_operand_coercions(expr, src, locals, members, &mut out);
    out
}

fn collect_operand_coercions(
    expr: &Expr,
    src: &str,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
    out: &mut Vec<(usize, String)>,
) {
    match &expr.kind {
        ExprKind::Binary { op, left, right } => {
            collect_operand_coercions(left, src, locals, members, out);
            collect_operand_coercions(right, src, locals, members, out);
            if is_comparison_op(*op) {
                if let (Some(lhs), Some(rhs)) = (
                    operand_ty(left, locals, members),
                    operand_ty(right, locals, members),
                ) && let Some(message) = comparison_message(&lhs, &rhs)
                {
                    out.push((crate::asdoc::javapos::java_pos(src, expr), message));
                }
            } else if is_number_op(*op) {
                for operand in [left, right] {
                    if let Some(ty) = operand_ty(operand, locals, members)
                        && let Some(message) = coerce_to_number(&ty)
                    {
                        out.push((crate::asdoc::javapos::java_pos(src, operand), message));
                    }
                }
            }
        }
        ExprKind::Unary {
            op: UnOp::Neg | UnOp::Plus | UnOp::BitNot,
            operand,
        } => {
            collect_operand_coercions(operand, src, locals, members, out);
            if let Some(ty) = operand_ty(operand, locals, members)
                && let Some(message) = coerce_to_number(&ty)
            {
                out.push((crate::asdoc::javapos::java_pos(src, operand), message));
            }
        }
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            collect_operand_coercions(callee, src, locals, members, out);
            for arg in args {
                collect_operand_coercions(arg, src, locals, members, out);
            }
        }
        ExprKind::Member { base, selector } => {
            collect_operand_coercions(base, src, locals, members, out);
            collect_selector_coercions(&selector.kind, src, locals, members, out);
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_operand_coercions(cond, src, locals, members, out);
            collect_operand_coercions(then_branch, src, locals, members, out);
            collect_operand_coercions(else_branch, src, locals, members, out);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => {
            collect_operand_coercions(operand, src, locals, members, out);
        }
        ExprKind::Paren(items) | ExprKind::Array(items) | ExprKind::Vector { items, .. } => {
            for item in items {
                collect_operand_coercions(item, src, locals, members, out);
            }
        }
        ExprKind::Object(pairs) => {
            for (_, value) in pairs {
                collect_operand_coercions(value, src, locals, members, out);
            }
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => {
            collect_operand_coercions(value, src, locals, members, out);
        }
        ExprKind::Assign { target, value, .. } => {
            collect_operand_coercions(target, src, locals, members, out);
            collect_operand_coercions(value, src, locals, members, out);
        }
        ExprKind::Coerce { expr, .. } => {
            collect_operand_coercions(expr, src, locals, members, out);
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    collect_operand_coercions(inner, src, locals, members, out);
                }
            }
        }
        ExprKind::Qualified(q) => {
            if let Some(inner) = &q.computed {
                collect_operand_coercions(inner, src, locals, members, out);
            }
        }
        _ => {}
    }
}

fn collect_selector_coercions(
    kind: &SelectorKind,
    src: &str,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
    out: &mut Vec<(usize, String)>,
) {
    match kind {
        SelectorKind::Computed(inner) => {
            collect_operand_coercions(inner, src, locals, members, out);
        }
        SelectorKind::Qualified(q) => {
            if let Some(inner) = &q.computed {
                collect_operand_coercions(inner, src, locals, members, out);
            }
        }
        SelectorKind::Descendants(inner) => {
            collect_selector_coercions(inner, src, locals, members, out);
        }
        SelectorKind::Filter(items) => {
            for item in items {
                collect_operand_coercions(item, src, locals, members, out);
            }
        }
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
    }
}

fn is_number_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Mod
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::ShrU
            | BinOp::BitAnd
            | BinOp::BitXor
            | BinOp::BitOr
    )
}

fn is_comparison_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::EqEq
            | BinOp::EqEqEq
            | BinOp::BangEq
            | BinOp::BangEqEq
            | BinOp::Lt
            | BinOp::LtEq
            | BinOp::Gt
            | BinOp::GtEq
    )
}

/// `Context.coerce` to `Number`
/// (`ConstantEvaluator.java:1683-1812` call sites,
/// `Context.java:765-791` conditions): null and numeric values
/// are silent, `Object` widens (subtype message), everything
/// else is unrelated.
fn coerce_to_number(from: &StaticTy) -> Option<String> {
    match from {
        StaticTy::Null | StaticTy::Int | StaticTy::Double => None,
        StaticTy::Object => Some(
            "Implicit coercion of a value with static type Object to a possibly unrelated type Number."
                .to_string(),
        ),
        other => Some(format!(
            "Implicit coercion of a value of type {} to an unrelated type Number.",
            other.name()
        )),
    }
}

/// Incompatible comparison operands
/// (`ConstantEvaluator.java:1598-1651`): silent when either
/// side is `Boolean`, when one type includes the other, for
/// XML/String pairs, and for null against non-numeric/non-
/// boolean types.
fn comparison_message(lhs: &StaticTy, rhs: &StaticTy) -> Option<String> {
    fn includes(a: &StaticTy, b: &StaticTy) -> bool {
        a == &StaticTy::Object
            || a == b
            || (matches!(a, StaticTy::Double) && matches!(b, StaticTy::Int))
    }
    let ok = matches!(lhs, StaticTy::Bool)
        || matches!(rhs, StaticTy::Bool)
        || includes(lhs, rhs)
        || includes(rhs, lhs)
        || (matches!(lhs, StaticTy::Xml) && matches!(rhs, StaticTy::Str))
        || (matches!(lhs, StaticTy::Str) && matches!(rhs, StaticTy::Xml));
    if ok {
        return None;
    }
    let null_bad = (matches!(lhs, StaticTy::Null) && rhs.is_numeric())
        || (matches!(rhs, StaticTy::Null) && lhs.is_numeric());
    if (matches!(lhs, StaticTy::Null) || matches!(rhs, StaticTy::Null)) && !null_bad {
        return None;
    }
    Some(format!(
        "Comparison between a value with static type {} and a possibly unrelated type {}.",
        lhs.name(),
        rhs.name()
    ))
}

/// Field-initializer coercion of the initializer's static
/// type to the declared field type (`Context.coerce`
/// conditions, `Context.java:765-791`): silent for null
/// values, `Boolean` targets, `Object`/`*` targets, numeric-
/// to-numeric conversions, equal types, and XML to `String`;
/// `Object` values widen (subtype message), everything else
/// is unrelated.
pub(crate) fn field_coercion_message(
    param_ty: Option<&TypeRef>,
    init: &Expr,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
) -> Option<String> {
    let target = param_ty?;
    let head = target.head();
    let leaf = head.rsplit('.').next().unwrap_or(&head);
    let from = match const_value(init) {
        Some(cv) => StaticTy::from_lit(cv),
        None => operand_ty(init, locals, members)?,
    };
    if matches!(from, StaticTy::Null)
        || matches!(leaf, "Boolean" | "*" | "Object")
        || (from.is_numeric() && matches!(leaf, "int" | "uint" | "Number"))
        || from.name() == leaf
        || (matches!(from, StaticTy::Xml) && leaf == "String")
    {
        return None;
    }
    if matches!(from, StaticTy::Object) {
        return Some(format!(
            "Implicit coercion of a value with static type Object to a possibly unrelated type {leaf}."
        ));
    }
    Some(format!(
        "Implicit coercion of a value of type {} to an unrelated type {leaf}.",
        from.name()
    ))
}
