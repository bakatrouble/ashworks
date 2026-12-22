//! Token shapes, keywords and operators.
//!
//! Portions derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/lexer/tokens.rs` and
//! `crates/rascal/src/internal/as2/lexer/operator.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: merged the upstream
//! operator table into this file; dropped the winnow `Parser` /
//! `ContainsToken` plumbing (the chumsky grammar matches on
//! `TokenKind` directly); token fields are public for the parser
//! and downstream diagnostics.

use crate::span::Span;
use ash_ast::as2::ast::TokenSpan;
use serde::Serialize;

/// One lexed token: kind, source span (byte offsets into the
/// BOM-stripped source) and raw source text. For `String` tokens
/// `raw` is the interior text between the quotes (upstream Rascal
/// convention, kept for parity); for `PCode` tokens it is the
/// interior of `@PCode { … }`.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize)]
pub struct Token<'a> {
    pub kind: TokenKind,
    pub span: Span,
    pub raw: &'a str,
}

impl<'a> Token<'a> {
    #[must_use]
    pub fn new(kind: TokenKind, span: Span, raw: &'a str) -> Self {
        Self { kind, span, raw }
    }
}

impl std::fmt::Display for Token<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.raw)
    }
}

impl TokenSpan for Token<'_> {
    fn token_span(&self) -> Span {
        self.span
    }
}

impl PartialEq<TokenKind> for Token<'_> {
    fn eq(&self, other: &TokenKind) -> bool {
        self.kind == *other
    }
}

/// Token categories (upstream `TokenKind`, unchanged).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum TokenKind {
    Identifier,
    Keyword(Keyword),
    Operator(Operator),
    Semicolon,
    String(QuoteKind),
    OpenParen,
    CloseParen,
    Comma,
    Newline,
    Unknown,
    Integer,
    Float,
    Question,
    Colon,
    OpenBrace,
    CloseBrace,
    Period,
    OpenBracket,
    CloseBracket,
    PCode,
    Hash,
}

impl TokenKind {
    /// Short human name for error messages ("expected X").
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Identifier => "identifier".to_string(),
            TokenKind::Keyword(keyword) => keyword.text().to_string(),
            TokenKind::Operator(operator) => operator.text().to_string(),
            TokenKind::Semicolon => "';'".to_string(),
            TokenKind::String(_) => "string".to_string(),
            TokenKind::OpenParen => "'('".to_string(),
            TokenKind::CloseParen => "')'".to_string(),
            TokenKind::Comma => "','".to_string(),
            TokenKind::Newline => "newline".to_string(),
            TokenKind::Unknown => "unknown".to_string(),
            TokenKind::Integer => "integer".to_string(),
            TokenKind::Float => "float".to_string(),
            TokenKind::Question => "'?'".to_string(),
            TokenKind::Colon => "':'".to_string(),
            TokenKind::OpenBrace => "'{'".to_string(),
            TokenKind::CloseBrace => "'}'".to_string(),
            TokenKind::Period => "'.'".to_string(),
            TokenKind::OpenBracket => "'['".to_string(),
            TokenKind::CloseBracket => "']'".to_string(),
            TokenKind::PCode => "@PCode".to_string(),
            TokenKind::Hash => "'#'".to_string(),
        }
    }
}

/// String quote flavor.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum QuoteKind {
    Double,
    Single,
}

/// Reserved words. `Add` exists upstream for the legacy `add`
/// operator but the upstream lexer never produces it (the match arm
/// is commented out upstream); kept for table parity — the lexer
/// maps `add` to `Identifier`, as upstream does.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum Keyword {
    Var,
    InstanceOf,
    New,
    TypeOf,
    Delete,
    In,
    Void,
    Function,
    Return,
    For,
    If,
    Else,
    Break,
    Continue,
    Throw,
    Try,
    Catch,
    Finally,
    IfFrameLoaded,
    TellTarget,
    Eq,
    Gt,
    Ge,
    Lt,
    Le,
    Ne,
    And,
    Or,
    Not,
    Add,
    While,
    Dynamic,
    Extends,
    Get,
    Implements,
    Interface,
    Private,
    Public,
    Set,
    Static,
    Case,
    Switch,
    Default,
    Class,
    With,
    Import,
}

impl Keyword {
    #[must_use]
    pub fn text(&self) -> &'static str {
        match self {
            Keyword::Var => "var",
            Keyword::InstanceOf => "instanceof",
            Keyword::New => "new",
            Keyword::TypeOf => "typeof",
            Keyword::Delete => "delete",
            Keyword::In => "in",
            Keyword::Void => "void",
            Keyword::Function => "function",
            Keyword::Return => "return",
            Keyword::For => "for",
            Keyword::If => "if",
            Keyword::Else => "else",
            Keyword::Break => "break",
            Keyword::Continue => "continue",
            Keyword::Throw => "throw",
            Keyword::Try => "try",
            Keyword::Catch => "catch",
            Keyword::Finally => "finally",
            Keyword::IfFrameLoaded => "ifFrameLoaded",
            Keyword::TellTarget => "tellTarget",
            Keyword::Eq => "eq",
            Keyword::Gt => "gt",
            Keyword::Ge => "ge",
            Keyword::Lt => "lt",
            Keyword::Le => "le",
            Keyword::Ne => "ne",
            Keyword::And => "and",
            Keyword::Or => "or",
            Keyword::Not => "not",
            Keyword::Add => "add",
            Keyword::While => "while",
            Keyword::Dynamic => "dynamic",
            Keyword::Extends => "extends",
            Keyword::Get => "get",
            Keyword::Implements => "implements",
            Keyword::Interface => "interface",
            Keyword::Private => "private",
            Keyword::Public => "public",
            Keyword::Set => "set",
            Keyword::Static => "static",
            Keyword::Case => "case",
            Keyword::Switch => "switch",
            Keyword::Default => "default",
            Keyword::Class => "class",
            Keyword::With => "with",
            Keyword::Import => "import",
        }
    }

    /// Keyword for an identifier's text, if reserved. Mirrors the
    /// upstream lexer's match (note: no `"add"` arm, as upstream).
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "var" => Keyword::Var,
            "instanceof" => Keyword::InstanceOf,
            "new" => Keyword::New,
            "typeof" => Keyword::TypeOf,
            "delete" => Keyword::Delete,
            "in" => Keyword::In,
            "void" => Keyword::Void,
            "function" => Keyword::Function,
            "return" => Keyword::Return,
            "for" => Keyword::For,
            "if" => Keyword::If,
            "else" => Keyword::Else,
            "break" => Keyword::Break,
            "continue" => Keyword::Continue,
            "throw" => Keyword::Throw,
            "try" => Keyword::Try,
            "catch" => Keyword::Catch,
            "finally" => Keyword::Finally,
            "ifFrameLoaded" => Keyword::IfFrameLoaded,
            "tellTarget" => Keyword::TellTarget,
            "eq" => Keyword::Eq,
            "gt" => Keyword::Gt,
            "ge" => Keyword::Ge,
            "lt" => Keyword::Lt,
            "le" => Keyword::Le,
            "ne" => Keyword::Ne,
            "and" => Keyword::And,
            "or" => Keyword::Or,
            "not" => Keyword::Not,
            "while" => Keyword::While,
            "dynamic" => Keyword::Dynamic,
            "extends" => Keyword::Extends,
            "get" => Keyword::Get,
            "implements" => Keyword::Implements,
            "interface" => Keyword::Interface,
            "private" => Keyword::Private,
            "public" => Keyword::Public,
            "set" => Keyword::Set,
            "static" => Keyword::Static,
            "case" => Keyword::Case,
            "switch" => Keyword::Switch,
            "default" => Keyword::Default,
            "class" => Keyword::Class,
            "with" => Keyword::With,
            "import" => Keyword::Import,
            _ => return None,
        })
    }
}

/// Operator tokens (upstream `Operator` table, unchanged).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum Operator {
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
    Increment,
    Decrement,
    BitAnd,
    BitAndAssign,
    BitOr,
    BitOrAssign,
    BitXor,
    BitXorAssign,
    BitNot,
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
    LogicalNot,
    NullCoalesce,
}

impl Operator {
    #[must_use]
    pub fn text(&self) -> &'static str {
        match self {
            Operator::BitShiftRightUnsignedAssign => ">>>=",
            Operator::BitShiftRightUnsigned => ">>>",
            Operator::BitShiftRightAssign => ">>=",
            Operator::BitShiftLeftAssign => "<<=",
            Operator::StrictNotEqual => "!==",
            Operator::StrictEqual => "===",
            Operator::Increment => "++",
            Operator::Decrement => "--",
            Operator::AddAssign => "+=",
            Operator::MultiplyAssign => "*=",
            Operator::DivideAssign => "/=",
            Operator::SubAssign => "-=",
            Operator::ModuloAssign => "%=",
            Operator::BitShiftRight => ">>",
            Operator::BitShiftLeft => "<<",
            Operator::BitAndAssign => "&=",
            Operator::BitOrAssign => "|=",
            Operator::BitXorAssign => "^=",
            Operator::LessThanEqual => "<=",
            Operator::GreaterThanEqual => ">=",
            Operator::Equal => "==",
            Operator::NotEqual => "!=",
            Operator::LogicalAnd => "&&",
            Operator::LogicalOr => "||",
            Operator::Add => "+",
            Operator::Assign => "=",
            Operator::Sub => "-",
            Operator::Divide => "/",
            Operator::Multiply => "*",
            Operator::Modulo => "%",
            Operator::BitAnd => "&",
            Operator::BitOr => "|",
            Operator::BitNot => "~",
            Operator::BitXor => "^",
            Operator::LessThan => "<",
            Operator::GreaterThan => ">",
            Operator::LogicalNot => "!",
            Operator::NullCoalesce => "??",
        }
    }
}
