// SPDX-License-Identifier: LGPL-3.0-or-later
//! Operator enums + tables (IR).

/// Binary operators (flavour-distinct where eval differs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `+` (AVM2 add).
    Add,
    /// `+` (AS2 string add).
    StringAdd,
    /// `-`.
    Sub,
    /// `*`.
    Mul,
    /// `/`.
    Div,
    /// `%`.
    Mod,
    /// `<<`.
    LShift,
    /// `>>`.
    RShift,
    /// `>>>`.
    URShift,
    /// `&`.
    BitAnd,
    /// `|`.
    BitOr,
    /// `^`.
    BitXor,
    /// `==`.
    Eq,
    /// `===`.
    StrictEq,
    /// `!=`.
    Neq,
    /// `!==`.
    StrictNeq,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
    /// `&&`.
    And,
    /// `||`.
    Or,
    /// AS2 `and` (SWF4 `ActionAnd` spelling).
    As2And,
    /// AS2 `or` (SWF4 `ActionOr` spelling).
    As2Or,
    /// `??`.
    NullCoalesce,
    /// `in`.
    In,
    /// `instanceof`.
    InstanceOf,
    /// `as`.
    As,
    /// `is`.
    Is,
}

/// Unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    /// `-x`.
    Neg,
    /// `+x`.
    Plus,
    /// `!x`.
    Not,
    /// `~x`.
    BitNot,
    /// `typeof x`.
    TypeOf,
    /// `++x`.
    PreInc,
    /// `--x`.
    PreDec,
    /// `x++`.
    PostInc,
    /// `x--`.
    PostDec,
}

impl UnOp {
    /// Operator text (prefix spelling; postfix operators
    /// spell their suffix text, placed by the caller).
    /// `TypeOf` spells without the trailing separator
    /// space (the token printer inserts it).
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Neg => "-",
            Self::Plus => "+",
            Self::Not => "!",
            Self::BitNot => "~",
            Self::TypeOf => "typeof",
            Self::PreInc | Self::PostInc => "++",
            Self::PreDec | Self::PostDec => "--",
        }
    }
}

impl BinOp {
    /// Operator text (Java `operator` field).
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::StringAdd => "add",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Mod => "%",
            Self::LShift => "<<",
            Self::RShift => ">>",
            Self::URShift => ">>>",
            Self::BitAnd => "&",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::Eq => "==",
            Self::StrictEq => "===",
            Self::Neq => "!=",
            Self::StrictNeq => "!==",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "&&",
            Self::Or => "||",
            Self::As2And => "and",
            Self::As2Or => "or",
            Self::NullCoalesce => "??",
            Self::In => "in",
            Self::InstanceOf => "instanceof",
            Self::As => "as",
            Self::Is => "is",
        }
    }
}
