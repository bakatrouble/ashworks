//! AS2 syntax AST (owned strings; no borrowed lifetimes).
//!
//! Portions derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/ast.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: crate-local imports; added
//! `DoWhile`, `TimelineHandler`, `IntrinsicClass`, `Error` (design
//! §7; upstream Debug parity kept). Step-0 redesign for a
//! single-AST printer: owned strings, raw numeric spelling
//! ([`IntLit`]/[`FloatLit`]), statement labels, and printer-only
//! escape variants ([`ExprKind::PseudoCall`], `RawText`) for
//! decompiler-emitted forms. Quote style/semicolons canonicalized.

pub mod build;
pub mod debug;
pub mod literal;
pub mod numbering;
pub mod operators;
pub mod trivia;

pub use literal::{FloatLit, IntLit};
pub use numbering::number_nodes;
pub use trivia::{
    Gap, NodeId, TokenSpan, Trivia, TriviaKind, TriviaSegment, TriviaTable, UNNUMBERED_NODE,
    gaps_for, split_gap,
};

use crate::as2::span::{Span, Spanned};
use serde::Serialize;
use std::collections::HashMap;

pub type Expr = Spanned<ExprKind>;
pub type Statement = Spanned<StatementKind>;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ExprKind {
    Constant(ConstantKind),
    Call {
        name: Box<Expr>,
        args: Vec<Expr>,
    },
    New {
        name: Box<Expr>,
        args: Vec<Expr>,
    },
    BinaryOperator(BinaryOperator, Box<Expr>, Box<Expr>),
    UnaryOperator(UnaryOperator, Box<Expr>),
    Parenthesis(Box<Expr>),
    Ternary {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// `{key: value, …}` fields. `Name` keys print verbatim
    /// (the parser form); `Computed` keys print parenthesized
    /// (decompiler-emitted only, resolution rejects them).
    InitObject(Vec<(ObjectKey, Expr)>),
    /// `(a, b, …)` comma expression (decompiler-emitted
    /// only; the parser represents for-header commas as
    /// [`ForCondition::Classic`] expression lists, and
    /// resolution rejects this node). Empty prints nothing.
    Comma(Vec<Expr>),
    /// `var name[:ty] [= init]` in expression position
    /// (decompiler-emitted only; resolution rejects it).
    Declare(Box<Spanned<Declaration>>),
    InitArray(Vec<Expr>),
    Field(Box<Expr>, Box<Expr>),
    /// Optional chaining (`base?.name`): the `name` child follows
    /// the `Field` convention (string constant for the dot form).
    /// Decompiler-emitted (ffdec null-conditional member); the
    /// parser also accepts the `?.name` spelling.
    NullConditional {
        base: Box<Expr>,
        name: Box<Expr>,
    },
    /// Type application (`object.<Params>`, E4X/AS3 form carried
    /// through for decompiled bodies). Hand-built by lowering;
    /// the parser accepts the `.<…>` spelling.
    ApplyType {
        object: Box<Expr>,
        params: Vec<Expr>,
    },
    /// Descendants access (`object..name`, E4X form). The `name`
    /// child is the full lowered selector expression.
    Descendants {
        object: Box<Expr>,
        name: Box<Expr>,
    },
    /// E4X filter (`object.(predicate)`).
    Filter {
        object: Box<Expr>,
        predicate: Box<Expr>,
    },
    TypeOf(Box<Expr>),
    Delete(Box<Expr>),
    Void(Box<Expr>),
    Function(Function),
    GetVariable(Box<Expr>),
    SetVariable(Box<Expr>, Box<Expr>),
    /// Decompiler pseudo-call (`§§pop`, `§§dup`, …): `name` is the
    /// full printed form including the `§§` prefix. Hand-built only
    /// (the lexer cannot produce `§`), for printer passthrough.
    PseudoCall {
        name: String,
        args: Vec<Expr>,
    },
    /// Opaque rendered source text, emitted verbatim by a printer
    /// (ffdec `Opaque` escape). Hand-built only; resolution rejects
    /// it loudly (no HIR form exists).
    RawText(String),
    /// Decompiler placeholder for a construct with no AS
    /// source form (unresolved marker, not-decompiled
    /// marker): the payload is the marker text, emitted
    /// verbatim by a printer. Only synthesized / lowered
    /// trees carry it; resolution rejects it like
    /// `RawText`.
    Placeholder(String),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ConstantKind {
    String(String),
    Identifier(String),
    Integer(IntLit),
    Float(FloatLit),
}

impl ConstantKind {
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    #[must_use]
    pub fn identifier(value: impl Into<String>) -> Self {
        Self::Identifier(value.into())
    }

    /// Integer constant with canonical spelling (`Integer(0)` etc.).
    #[must_use]
    pub fn integer(value: i32) -> Self {
        Self::Integer(IntLit::new(value))
    }

    /// Float constant with canonical spelling.
    #[must_use]
    pub fn float(value: f64) -> Self {
        Self::Float(FloatLit::new(value))
    }
}

pub use operators::{Affix, BinaryOperator, UnaryOperator};

/// Object-literal field key.
#[derive(Clone, Serialize, PartialEq)]
pub enum ObjectKey {
    /// Bare/printed key text (parser form).
    Name(String),
    /// `(expr)` parenthesized key (decompiler-emitted only).
    Computed(Box<Expr>),
}

// Manual `Debug` so parser-produced `Name` keys keep the
// Rascal-oracle dump shape (bare string).
impl std::fmt::Debug for ObjectKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(name) => write!(f, "{name:?}"),
            Self::Computed(expr) => f.debug_tuple("Computed").field(expr).finish(),
        }
    }
}

#[derive(Clone, Serialize, PartialEq)]
pub enum StatementKind {
    Declare(Vec<Spanned<Declaration>>),
    Return(Vec<Expr>),
    Throw(Vec<Expr>),
    Expr(Expr),
    Block(Vec<Statement>),
    ForIn {
        condition: ForCondition,
        body: Box<Statement>,
    },
    While {
        condition: Expr,
        body: Box<Statement>,
    },
    If {
        condition: Expr,
        yes: Box<Statement>,
        no: Option<Box<Statement>>,
    },
    /// `break [label];` — `None` is the plain upstream form.
    Break(Option<String>),
    /// `continue [label];` — `None` is the plain upstream form.
    Continue(Option<String>),
    Try(TryCatch),
    WaitForFrame {
        frame: Expr,
        scene: Option<Expr>,
        if_loaded: Box<Statement>,
    },
    TellTarget {
        target: Expr,
        body: Box<Statement>,
    },
    /// `@PCode { … }` inline listing as structured
    /// instruction items (the shared `genco-lang-avmasm`
    /// model; the AS2 parser converts the raw block text
    /// into lines at parse time).
    InlinePCode(Vec<genco_lang_avmasm::Line>),
    With {
        target: Expr,
        body: Box<Statement>,
    },
    Switch {
        target: Expr,
        elements: Vec<SwitchElement>,
    },
    Import(Import),
    Interface {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        body: Vec<Spanned<FunctionSignature>>,
    },
    Class {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        implements: Vec<Spanned<String>>,
        members: Vec<(Spanned<ClassMember>, HashMap<ClassMemberAttribute, Span>)>,
    },
    Include(String),
    /// `do body while (condition);` (addition; upstream rejects).
    DoWhile {
        condition: Expr,
        body: Box<Statement>,
    },
    /// Timeline handler `on(event)`/`onClipEvent(event)` (addition).
    TimelineHandler {
        clip_event: bool,
        event: Spanned<String>,
        body: Box<Statement>,
    },
    /// `intrinsic class …` (addition; treated interface-style).
    IntrinsicClass {
        name: Spanned<String>,
        extends: Option<Spanned<String>>,
        implements: Vec<Spanned<String>>,
        members: Vec<(Spanned<ClassMember>, HashMap<ClassMemberAttribute, Span>)>,
    },
    /// Parser recovery placeholder; resolution treats as no-op.
    Error,
    /// `#strict;` directive (decompiler-emitted only;
    /// resolution rejects it like `RawText`).
    StrictMode,
    /// `label: stmt` — decompiler loop labels (`loop1:` …) and
    /// source labels. Resolution unwraps to the body (the HIR has
    /// no labeled-break concept yet).
    Labeled {
        label: String,
        body: Box<Statement>,
    },
    /// Opaque rendered source text, emitted verbatim by a printer
    /// (ffdec `Text` escape, captured comments/declarations).
    /// Hand-built only; resolution rejects it loudly.
    RawText(String),
    /// Decompiler placeholder statement for a construct
    /// with no AS source form: the payload is the marker
    /// text, emitted verbatim by a printer (statement
    /// termination canonicalized like `RawText`). Only
    /// synthesized / lowered trees carry it.
    Placeholder(String),
    /// Standalone `//` comment line (decompiler
    /// `Stmt::Comment`): the full comment text including
    /// the `//` prefix, mirroring the AS3 kind. Only
    /// synthesized / lowered trees carry it.
    Comment(String),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Import {
    pub path: Vec<String>,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ClassMember {
    Function(Function),
    Variable(Declaration),
}

#[derive(Debug, Clone, Serialize, PartialEq, Hash, Eq)]
pub enum ClassMemberAttribute {
    Static,
    Public,
    Private,
    /// `intrinsic` member prefix (addition).
    Intrinsic,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum SwitchElement {
    Case(Box<Expr>),
    Default,
    Statement(Box<Statement>),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum ForCondition {
    Enumerate {
        variable: String,
        declare: bool,
        object: Expr,
    },
    Classic {
        initialize: Option<Box<Statement>>,
        // This is technically incorrect, we treat `a++, b++` as two different expressions, but they should be one (and we'd have a `Next(a, b)` expression)
        // Unfortunately that seems difficult to implement _correctly_, so this is a good stopgap (did anyone even use `,` in regular code, outside for loops?)
        condition: Vec<Expr>,
        update: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Function {
    pub signature: FunctionSignature,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FunctionSignature {
    pub name: Option<Spanned<String>>,
    pub args: Vec<FunctionArgument>,
    pub return_type: Option<Spanned<String>>,
    pub function_type: FunctionType,
}

#[derive(Debug, Clone, Serialize, PartialEq, Copy)]
pub enum FunctionType {
    Regular,
    Getter,
    Setter,
    /// `function get set name(…)` (decompiler-emitted only;
    /// the parser never produces it and resolution rejects
    /// it loudly).
    GetterSetter,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FunctionArgument {
    pub name: String,
    pub type_name: Option<Spanned<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Declaration {
    pub name: Spanned<String>,
    pub value: Option<Expr>,
    pub type_name: Option<Spanned<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TryCatch {
    pub try_body: Vec<Statement>,
    pub typed_catches: Vec<(Spanned<String>, Catch)>,
    pub catch_all: Option<Catch>,
    pub finally: Vec<Statement>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Catch {
    pub name: Spanned<String>,
    pub body: Vec<Statement>,
}

#[derive(Debug, Serialize)]
pub struct Document {
    pub statements: Vec<Statement>,
}
