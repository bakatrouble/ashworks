// SPDX-License-Identifier: LGPL-3.0-or-later
//! Single-sourced precedence/shape queries over the IR
//! (Java `GraphTargetItem.getPrecedence` constants,
//! `graph_target_item/precedence.rs`; §2A).
//!
//! One precedence function: wrap rules live in the printer
//! (binary left `>` / right `>=`, unary operand `>`,
//! call/member base `> Primary`), never per node.

use super::ops::{BinOp, UnOp};
use super::{Expr, ExprKind, Lit};

/// Precedence levels in binding order (Java constants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prec {
    /// `PRECEDENCE_PRIMARY`.
    Primary = 0,
    /// `PRECEDENCE_POSTFIX`.
    Postfix = 1,
    /// `PRECEDENCE_UNARY`.
    Unary = 2,
    /// `PRECEDENCE_MULTIPLICATIVE`.
    Multiplicative = 3,
    /// `PRECEDENCE_ADDITIVE`.
    Additive = 4,
    /// `PRECEDENCE_BITWISESHIFT`.
    BitwiseShift = 5,
    /// `PRECEDENCE_RELATIONAL`.
    Relational = 6,
    /// `PRECEDENCE_EQUALITY`.
    Equality = 7,
    /// `PRECEDENCE_BITWISEAND`.
    BitwiseAnd = 8,
    /// `PRECEDENCE_BITWISEXOR`.
    BitwiseXor = 9,
    /// `PRECEDENCE_BITWISEOR`.
    BitwiseOr = 10,
    /// `PRECEDENCE_LOGICALAND`.
    LogicalAnd = 11,
    /// `PRECEDENCE_LOGICALOR`.
    LogicalOr = 12,
    /// `PRECEDENCE_NULLCOALESCE`.
    NullCoalesce = 13,
    /// `PRECEDENCE_CONDITIONAL`.
    Conditional = 14,
    /// `PRECEDENCE_ASSIGNMENT`.
    Assignment = 15,
    /// `PRECEDENCE_COMMA`.
    Comma = 16,
    /// `NOPRECEDENCE` (never wraps, never wrapped-for).
    None = 17,
}

impl Prec {
    /// From a Java precedence constant (clamped to range).
    #[must_use]
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Primary,
            1 => Self::Postfix,
            2 => Self::Unary,
            3 => Self::Multiplicative,
            4 => Self::Additive,
            5 => Self::BitwiseShift,
            6 => Self::Relational,
            7 => Self::Equality,
            8 => Self::BitwiseAnd,
            9 => Self::BitwiseXor,
            10 => Self::BitwiseOr,
            11 => Self::LogicalAnd,
            12 => Self::LogicalOr,
            13 => Self::NullCoalesce,
            14 => Self::Conditional,
            15 => Self::Assignment,
            16 => Self::Comma,
            _ => Self::None,
        }
    }
}

/// Binary-operator precedence (single-sourced table).
#[must_use]
pub fn binop_prec(op: BinOp) -> Prec {
    match op {
        BinOp::Mul | BinOp::Div | BinOp::Mod => Prec::Multiplicative,
        BinOp::Add | BinOp::StringAdd | BinOp::Sub => Prec::Additive,
        BinOp::LShift | BinOp::RShift | BinOp::URShift => Prec::BitwiseShift,
        BinOp::Lt
        | BinOp::Le
        | BinOp::Gt
        | BinOp::Ge
        | BinOp::In
        | BinOp::InstanceOf
        | BinOp::As
        | BinOp::Is => Prec::Relational,
        BinOp::Eq | BinOp::StrictEq | BinOp::Neq | BinOp::StrictNeq => Prec::Equality,
        BinOp::BitAnd => Prec::BitwiseAnd,
        BinOp::BitXor => Prec::BitwiseXor,
        BinOp::BitOr => Prec::BitwiseOr,
        BinOp::And | BinOp::As2And => Prec::LogicalAnd,
        BinOp::Or | BinOp::As2Or => Prec::LogicalOr,
        BinOp::NullCoalesce => Prec::NullCoalesce,
    }
}

/// The one precedence function (Java `getPrecedence`).
#[must_use]
pub fn precedence(expr: &Expr) -> Prec {
    match &expr.kind {
        ExprKind::Binary { op, .. } => binop_prec(*op),
        ExprKind::IncAmt { .. } => Prec::Additive,
        ExprKind::Unary { op, .. } => match op {
            UnOp::PostInc | UnOp::PostDec => Prec::Postfix,
            _ => Prec::Unary,
        },
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => precedence(value),
        // Set-temporary expressions carry the legacy
        // `PRECEDENCE_ASSIGNMENT` of `SetTemporaryItem`.
        ExprKind::Temp { set: true, .. } | ExprKind::Assign { .. } | ExprKind::As2Store { .. } => {
            Prec::Assignment
        }
        ExprKind::As2Class { .. } | ExprKind::As2Interface { .. } => Prec::None,
        ExprKind::AssignLocal { hide_value, .. } => {
            if *hide_value {
                Prec::Primary
            } else {
                Prec::Assignment
            }
        }
        ExprKind::Conditional { .. } => Prec::Conditional,
        ExprKind::Comma(_) => Prec::Comma,
        ExprKind::Delete { .. } => Prec::Unary,
        ExprKind::Opaque { prec, .. } => Prec::from_i32(*prec),
        // IntegerValueAvm2Item smart formatting
        // (detect_format): factored values carry
        // MULTIPLICATIVE precedence (converter flag).
        ExprKind::Lit(Lit::Int(_, _, true)) => Prec::Multiplicative,
        ExprKind::Lit(_)
        | ExprKind::Local { .. }
        | ExprKind::This { .. }
        | ExprKind::Global
        | ExprKind::GetLex { .. }
        | ExprKind::Slot { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::New { .. }
        | ExprKind::GetDefByName { .. }
        | ExprKind::SuperMember { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::NameExpr { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::ArrayLit(_)
        | ExprKind::ObjectLit(_)
        | ExprKind::FunctionRef { .. }
        | ExprKind::ApplyType { .. }
        | ExprKind::Descendants { .. }
        | ExprKind::Next { .. }
        | ExprKind::HasNext { .. }
        | ExprKind::CheckFilter { .. }
        | ExprKind::Filter { .. }
        | ExprKind::Exception { .. }
        | ExprKind::Temp { set: false, .. }
        | ExprKind::GetVariable { .. }
        | ExprKind::Swap
        | ExprKind::Paren(_)
        | ExprKind::Pop(_, _)
        | ExprKind::Default
        | ExprKind::As2Function { .. }
        | ExprKind::As2VarDecl { .. }
        | ExprKind::As2StrictMode { .. }
        | ExprKind::Empty => Prec::Primary,
    }
}

/// Whether the printer wraps `child` when it appears as
/// `side` of a parent at `parent_prec` under `rule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapSide {
    /// Binary left operand (wraps when `>`).
    Left,
    /// Binary right operand (wraps when `>=`).
    Right,
    /// Unary operand / member base / call callee (wraps `>`).
    Operand,
}

/// Shared wrap decision (`BinaryOpItemBase::appendBinaryTo`,
/// `UnaryOpItem.appendTo`, call/member base rules).
#[must_use]
pub fn wraps(child: &Expr, parent_prec: Prec, side: WrapSide) -> bool {
    let child_prec = precedence(child);
    if child_prec == Prec::None {
        return false;
    }
    match side {
        WrapSide::Left | WrapSide::Operand => child_prec > parent_prec,
        WrapSide::Right => child_prec >= parent_prec,
    }
}
