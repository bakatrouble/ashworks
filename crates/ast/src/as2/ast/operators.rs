//! Binary/unary operator enums for the AS2 AST (extracted for
//! the layout gate; re-exported from `super`).

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum BinaryOperator {
    Add,
    Assign,
    AddAssign,
    Sub,
    SubAssign,
    Divide,
    DivideAssign,
    Multiply,
    MultiplyAssign,
    Modulo,
    ModuloAssign,
    BitAnd,
    BitAndAssign,
    BitOr,
    BitOrAssign,
    BitXor,
    BitXorAssign,
    BitShiftLeft,
    BitShiftLeftAssign,
    BitShiftRight,
    BitShiftRightAssign,
    BitShiftRightUnsigned,
    BitShiftRightUnsignedAssign,
    Equal,
    StrictEqual,
    NotEqual,
    StrictNotEqual,
    LessThan,
    LessThanEqual,
    GreaterThan,
    GreaterThanEqual,
    LogicalAnd,
    LogicalOr,
    InstanceOf,
    StringEqual,
    StringGreaterThan,
    StringGreaterThanEqual,
    StringLessThan,
    StringLessThanEqual,
    StringNotEqual,
    BooleanAnd,
    BooleanOr,
    StringAdd,
    /// `a in b` (decompiler-emitted outside `for-in` headers).
    In,
    /// `a as b` type coercion test (decompiler-emitted).
    As,
    /// `a is b` type test (decompiler-emitted).
    Is,
    /// `a ?? b` null coalesce (decompiler-emitted; symbolic).
    NullCoalesce,
}

impl BinaryOperator {
    /// Keyword spelling for operators with no symbolic form
    /// (`a eq b`, `a add b`, …), for a printer; `None` for operators
    /// printed symbolically.
    #[must_use]
    pub const fn keyword_text(self) -> Option<&'static str> {
        Some(match self {
            Self::InstanceOf => "instanceof",
            Self::StringEqual => "eq",
            Self::StringGreaterThan => "gt",
            Self::StringGreaterThanEqual => "ge",
            Self::StringLessThan => "lt",
            Self::StringLessThanEqual => "le",
            Self::StringNotEqual => "ne",
            Self::BooleanAnd => "and",
            Self::BooleanOr => "or",
            Self::StringAdd => "add",
            Self::In => "in",
            Self::As => "as",
            Self::Is => "is",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum UnaryOperator {
    Sub,
    Add,
    BitNot,
    Increment(Affix),
    Decrement(Affix),
    LogicalNot,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Affix {
    Postfix,
    Prefix,
}
