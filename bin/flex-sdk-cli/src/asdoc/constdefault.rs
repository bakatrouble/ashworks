//! Constant evaluation of parameter-default initializers
//! and the reference's default-value type check
//! (`checkDefaultValue`, `ConstantEvaluator.java:3041`;
//! see `paramdefault` module docs).

use std::collections::HashMap;

use asc_frontend::ast::{BinOp, Expr, ExprKind, TypeExpression, UnOp};

use crate::asdoc::coercion::operand_ty;

/// Constant literal type of an initializer expression, as the
/// reference's `ConstantEvaluator` folds it: literals,
/// parenthesized literals, signed numeric literals (folded by
/// `NodeFactory.java:2257-2268`), and arithmetic folds over
/// numeric constants (typed `Number`, probed). Anything else
/// (calls, names, comparisons, string concatenation) has no
/// constant value here.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LitTy {
    Str,
    Int,
    Double,
    Bool,
    Null,
}

impl LitTy {
    fn name(self) -> &'static str {
        match self {
            LitTy::Str => "String",
            LitTy::Int => "int",
            LitTy::Double => "Number",
            LitTy::Bool => "Boolean",
            LitTy::Null => "Null",
        }
    }

    fn is_numeric(self) -> bool {
        matches!(self, LitTy::Int | LitTy::Double)
    }
}

pub(crate) fn const_value(expr: &Expr) -> Option<LitTy> {
    match &expr.kind {
        ExprKind::Str(_) => Some(LitTy::Str),
        ExprKind::Number(text) => Some(num_ty(text)),
        ExprKind::Bool(_) => Some(LitTy::Bool),
        ExprKind::Null => Some(LitTy::Null),
        ExprKind::Paren(items) => items.last().and_then(const_value),
        // Signed literals fold only for direct numeric literal
        // operands (`NodeFactory.java:2257-2268`); a signed
        // folded binary operand stays non-constant (probed).
        ExprKind::Unary {
            op: UnOp::Neg | UnOp::Plus,
            operand,
        } => numeric_literal_ty(operand),
        ExprKind::Binary {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
            left,
            right,
        } => {
            let lhs = const_value(left)?;
            let rhs = const_value(right)?;
            if lhs.is_numeric() && rhs.is_numeric() {
                Some(LitTy::Double)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Whether the expression is a direct numeric literal, the
/// shape the reference parser folds signed literals into
/// (`NodeFactory.java:2257-2268`); a parenthesized literal is
/// a list node there and does not fold (probed).
pub(crate) fn is_numeric_literal(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Number(_))
}

fn num_ty(text: &str) -> LitTy {
    let t = text.trim();
    if t.contains('.') || t.contains('e') || t.contains('E') {
        LitTy::Double
    } else {
        LitTy::Int
    }
}

fn numeric_literal_ty(expr: &Expr) -> Option<LitTy> {
    match &expr.kind {
        ExprKind::Number(text) => Some(num_ty(text)),
        _ => None,
    }
}

/// Whether the expression contains a unary operator over a
/// statically-known operand that the reference does not fold
/// (`!`/`~` over constants, `-`/`+` over non-literal operands):
/// evaluating it is non-constant (probed).
pub(crate) fn has_unknown_const_unary(
    expr: &Expr,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
) -> bool {
    match &expr.kind {
        ExprKind::Unary { op, operand } => {
            let folded = matches!(op, UnOp::Neg | UnOp::Plus) && is_numeric_literal(operand);
            (!folded
                && matches!(op, UnOp::Neg | UnOp::Plus | UnOp::Not | UnOp::BitNot)
                && operand_ty(operand, locals, members).is_some())
                || has_unknown_const_unary(operand, locals, members)
        }
        ExprKind::Paren(items) => items
            .iter()
            .any(|item| has_unknown_const_unary(item, locals, members)),
        _ => false,
    }
}

/// Whether the expression contains a binary operation over
/// statically-known operands that the reference does not fold
/// to a constant (comparisons, logical/bitwise operators,
/// arithmetic over string/boolean/array/object constants):
/// evaluating it is non-constant (probed).
pub(crate) fn has_unknown_const_binary(
    expr: &Expr,
    locals: &HashMap<String, String>,
    members: Option<&HashMap<String, String>>,
) -> bool {
    match &expr.kind {
        ExprKind::Binary { left, right, .. } => {
            let unknown = const_value(expr).is_none()
                && operand_ty(left, locals, members).is_some()
                && operand_ty(right, locals, members).is_some();
            unknown
                || has_unknown_const_binary(left, locals, members)
                || has_unknown_const_binary(right, locals, members)
        }
        ExprKind::Paren(items) => items
            .iter()
            .any(|item| has_unknown_const_binary(item, locals, members)),
        _ => false,
    }
}

/// The `Incompatible default value …` message for a constant
/// initializer whose type the declared parameter type rejects
/// (`checkDefaultValue`, `ConstantEvaluator.java:3041-3180`:
/// numeric targets accept any numeric constant via conversion,
/// `String`/`Array`/`XML`/`Function`/`Class` accept only their
/// own type and null, `Boolean` only boolean, and every other
/// target — `Object`, untyped, custom classes — accepts any).
/// `None` when the initializer is not a folded constant or
/// the value is compatible.
pub(crate) fn incompatible_message(
    param_ty: Option<&TypeExpression>,
    expr: &Expr,
) -> Option<String> {
    let from = const_value(expr)?;
    let target = param_ty?;
    let leaf = target.base.rsplit('.').next().unwrap_or(&target.base);
    // `*`/`Object`/custom targets fall through to accept-any.
    let compatible = match leaf {
        "String" => matches!(from, LitTy::Str | LitTy::Null),
        "Boolean" => from == LitTy::Bool,
        "Number" | "int" | "uint" => from.is_numeric(),
        "Array" | "XML" | "Function" | "Class" => from == LitTy::Null,
        _ => true,
    };
    if compatible {
        None
    } else {
        Some(format!(
            "Incompatible default value of type {} where {leaf} is expected.",
            from.name()
        ))
    }
}
