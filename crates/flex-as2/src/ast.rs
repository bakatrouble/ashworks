//! AS2 syntax AST (borrowed from the source text).
//!
//! Portions derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/ast.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): crate-local imports;
//! added `DoWhile`, `TimelineHandler`, `IntrinsicClass` statement
//! variants, `ClassMemberAttribute::Intrinsic`, and an `Error`
//! recovery statement (design §7 gap fixes; no upstream sample
//! exercises the new variants, so upstream Debug parity is kept).

use crate::span::{Span, Spanned};
use crate::tokens::Keyword;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::HashMap;

pub type Expr<'a> = Spanned<ExprKind<'a>>;
pub type Statement<'a> = Spanned<StatementKind<'a>>;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ExprKind<'a> {
    Constant(ConstantKind<'a>),
    Call {
        name: Box<Expr<'a>>,
        args: Vec<Expr<'a>>,
    },
    New {
        name: Box<Expr<'a>>,
        args: Vec<Expr<'a>>,
    },
    BinaryOperator(BinaryOperator, Box<Expr<'a>>, Box<Expr<'a>>),
    UnaryOperator(UnaryOperator, Box<Expr<'a>>),
    Parenthesis(Box<Expr<'a>>),
    Ternary {
        condition: Box<Expr<'a>>,
        yes: Box<Expr<'a>>,
        no: Box<Expr<'a>>,
    },
    InitObject(Vec<(&'a str, Expr<'a>)>),
    InitArray(Vec<Expr<'a>>),
    Field(Box<Expr<'a>>, Box<Expr<'a>>),
    TypeOf(Box<Expr<'a>>),
    Delete(Box<Expr<'a>>),
    Void(Box<Expr<'a>>),
    Function(Function<'a>),
    GetVariable(Box<Expr<'a>>),
    SetVariable(Box<Expr<'a>>, Box<Expr<'a>>),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ConstantKind<'a> {
    String(Cow<'a, str>),
    Identifier(&'a str),
    Float(f64),
    Integer(i32),
}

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
}

impl BinaryOperator {
    #[expect(dead_code, reason = "used by the chumsky parser (next slice)")]
    pub(crate) fn for_keyword(keyword: Keyword) -> Option<BinaryOperator> {
        match keyword {
            Keyword::InstanceOf => Some(BinaryOperator::InstanceOf),
            Keyword::Eq => Some(BinaryOperator::StringEqual),
            Keyword::Gt => Some(BinaryOperator::StringGreaterThan),
            Keyword::Ge => Some(BinaryOperator::StringGreaterThanEqual),
            Keyword::Lt => Some(BinaryOperator::StringLessThan),
            Keyword::Le => Some(BinaryOperator::StringLessThanEqual),
            Keyword::Ne => Some(BinaryOperator::StringNotEqual),
            Keyword::And => Some(BinaryOperator::BooleanAnd),
            Keyword::Or => Some(BinaryOperator::BooleanOr),
            Keyword::Add => Some(BinaryOperator::StringAdd),
            _ => None,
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

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum StatementKind<'a> {
    Declare(Vec<Spanned<Declaration<'a>>>),
    Return(Vec<Expr<'a>>),
    Throw(Vec<Expr<'a>>),
    Expr(Expr<'a>),
    Block(Vec<Statement<'a>>),
    ForIn {
        condition: ForCondition<'a>,
        body: Box<Statement<'a>>,
    },
    While {
        condition: Expr<'a>,
        body: Box<Statement<'a>>,
    },
    If {
        condition: Expr<'a>,
        yes: Box<Statement<'a>>,
        no: Option<Box<Statement<'a>>>,
    },
    Break,
    Continue,
    Try(TryCatch<'a>),
    WaitForFrame {
        frame: Expr<'a>,
        scene: Option<Expr<'a>>,
        if_loaded: Box<Statement<'a>>,
    },
    TellTarget {
        target: Expr<'a>,
        body: Box<Statement<'a>>,
    },
    InlinePCode(&'a str),
    With {
        target: Expr<'a>,
        body: Box<Statement<'a>>,
    },
    Switch {
        target: Expr<'a>,
        elements: Vec<SwitchElement<'a>>,
    },
    Import(Import<'a>),
    Interface {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        body: Vec<Spanned<FunctionSignature<'a>>>,
    },
    Class {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        implements: Vec<Spanned<String>>,
        members: Vec<(
            Spanned<ClassMember<'a>>,
            HashMap<ClassMemberAttribute, Span>,
        )>,
    },
    Include(Cow<'a, str>),
    /// `do body while (condition);` (FLEX-324 addition; upstream
    /// Rascal has no `do` token and rejects this syntax).
    DoWhile {
        condition: Expr<'a>,
        body: Box<Statement<'a>>,
    },
    /// Timeline handler `on(event) { … }` (button) or
    /// `onClipEvent(event) { … }` (movie clip) (FLEX-324 addition;
    /// upstream parses these as a call plus a block and silently
    /// miscompiles them — design §7).
    TimelineHandler {
        clip_event: bool,
        event: Spanned<&'a str>,
        body: Box<Statement<'a>>,
    },
    /// `intrinsic class …` (FLEX-324 addition; upstream has no
    /// `intrinsic` keyword). Carries the same fields as `Class`;
    /// resolution/codegen treat it interface-style.
    IntrinsicClass {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        implements: Vec<Spanned<String>>,
        members: Vec<(
            Spanned<ClassMember<'a>>,
            HashMap<ClassMemberAttribute, Span>,
        )>,
    },
    /// Error-recovery placeholder produced by the parser's
    /// statement-level recovery (mirrors asc-parser's
    /// `StmtKind::Error` convention). Never produced for valid
    /// input; resolution treats it as a no-op.
    Error,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Import<'a> {
    pub path: Vec<&'a str>,
    pub name: &'a str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ClassMember<'a> {
    Function(Function<'a>),
    Variable(Declaration<'a>),
}

#[derive(Debug, Clone, Serialize, PartialEq, Hash, Eq)]
pub enum ClassMemberAttribute {
    Static,
    Public,
    Private,
    /// `intrinsic` member prefix (FLEX-324 addition).
    Intrinsic,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum SwitchElement<'a> {
    Case(Expr<'a>),
    Default,
    Statement(Box<Statement<'a>>),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ForCondition<'a> {
    Enumerate {
        variable: &'a str,
        declare: bool,
        object: Expr<'a>,
    },
    Classic {
        initialize: Option<Box<Statement<'a>>>,
        // This is technically incorrect, we treat `a++, b++` as two different expressions, but they should be one (and we'd have a `Next(a, b)` expression)
        // Unfortunately that seems difficult to implement _correctly_, so this is a good stopgap (did anyone even use `,` in regular code, outside for loops?)
        condition: Vec<Expr<'a>>,
        update: Vec<Expr<'a>>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Function<'a> {
    pub signature: FunctionSignature<'a>,
    pub body: Vec<Statement<'a>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FunctionSignature<'a> {
    pub name: Option<Spanned<&'a str>>,
    pub args: Vec<FunctionArgument<'a>>,
    pub return_type: Option<Spanned<&'a str>>,
    pub function_type: FunctionType,
}

#[derive(Debug, Clone, Serialize, PartialEq, Copy)]
pub enum FunctionType {
    Regular,
    Getter,
    Setter,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FunctionArgument<'a> {
    pub name: &'a str,
    pub type_name: Option<Spanned<&'a str>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Declaration<'a> {
    pub name: Spanned<&'a str>,
    pub value: Option<Expr<'a>>,
    pub type_name: Option<Spanned<&'a str>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TryCatch<'a> {
    pub try_body: Vec<Statement<'a>>,
    pub typed_catches: Vec<(Spanned<&'a str>, Catch<'a>)>,
    pub catch_all: Option<Catch<'a>>,
    pub finally: Vec<Statement<'a>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Catch<'a> {
    pub name: Spanned<&'a str>,
    pub body: Vec<Statement<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Document<'src> {
    pub statements: Vec<Statement<'src>>,
}
