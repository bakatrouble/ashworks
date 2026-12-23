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

    /// Canonical source spelling of the operator (symbolic,
    /// or the keyword spelling for word operators).
    #[must_use]
    pub const fn text(self) -> &'static str {
        if let Some(keyword) = self.keyword_text() {
            return keyword;
        }
        match self {
            Self::Add => "+",
            Self::Assign => "=",
            Self::AddAssign => "+=",
            Self::Sub => "-",
            Self::SubAssign => "-=",
            Self::Divide => "/",
            Self::DivideAssign => "/=",
            Self::Multiply => "*",
            Self::MultiplyAssign => "*=",
            Self::Modulo => "%",
            Self::ModuloAssign => "%=",
            Self::BitAnd => "&",
            Self::BitAndAssign => "&=",
            Self::BitOr => "|",
            Self::BitOrAssign => "|=",
            Self::BitXor => "^",
            Self::BitXorAssign => "^=",
            Self::BitShiftLeft => "<<",
            Self::BitShiftLeftAssign => "<<=",
            Self::BitShiftRight => ">>",
            Self::BitShiftRightAssign => ">>=",
            Self::BitShiftRightUnsigned => ">>>",
            Self::BitShiftRightUnsignedAssign => ">>>=",
            Self::Equal => "==",
            Self::StrictEqual => "===",
            Self::NotEqual => "!=",
            Self::StrictNotEqual => "!==",
            Self::LessThan => "<",
            Self::LessThanEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanEqual => ">=",
            Self::LogicalAnd => "&&",
            Self::LogicalOr => "||",
            Self::NullCoalesce => "??",
            // Word operators handled by `keyword_text` above.
            Self::InstanceOf
            | Self::StringEqual
            | Self::StringGreaterThan
            | Self::StringGreaterThanEqual
            | Self::StringLessThan
            | Self::StringLessThanEqual
            | Self::StringNotEqual
            | Self::BooleanAnd
            | Self::BooleanOr
            | Self::StringAdd
            | Self::In
            | Self::As
            | Self::Is => "",
        }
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
