//! Expression nodes and operators.

use super::member::{FunctionDef, Iterator, Qualified, Selector};
use super::ty::TypeRef;
use crate::as3::span::Span;
use ash_ids::{NodeId, Symbol};

/// An expression with its source span. Mirrors `Node.pos`: every Java node
/// carries a position, and the semantic passes need them on expressions
/// (not just declaration roots) for diagnostics.
///
/// `id` is the per-file [NodeId] assigned by the post-parse
/// numbering pass (`crate::as3::visit::number_nodes`); hand-built nodes carry
/// [`super::UNNUMBERED_NODE`]. Equality and `Debug` ignore `id`
/// (identity is not content: numbering must not change tree
/// comparison or shape dumps).
#[derive(Clone)]
pub struct Expr {
    pub id: NodeId,
    pub kind: ExprKind,
    pub span: Span,
}

impl PartialEq for Expr {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Expr")
            .field("kind", &self.kind)
            .field("span", &self.span)
            .finish()
    }
}

impl Expr {
    /// Build an expression node covering `span` (unnumbered until the
    /// post-parse numbering pass runs).
    #[must_use]
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self {
            id: super::UNNUMBERED_NODE,
            kind,
            span,
        }
    }

    /// Build a spanless expression for hand-built / synthesized
    /// trees (zero span, unnumbered). Prefer this over inventing a
    /// dummy [`Span`] at each construction site.
    #[must_use]
    pub fn spanless(kind: ExprKind) -> Self {
        Self::new(kind, Span::ZERO)
    }
}

/// Object-literal field key, retaining its source form: the
/// reference converts string/numeric keys with `convert.s` but
/// pushes identifier keys bare. Mirrors `LiteralFieldNode`'s
/// name expression kind.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectKey {
    /// `ident:` — bare identifier.
    Ident(Symbol),
    /// `"str":` — string literal (unquoted text).
    Str(String),
    /// `42:` — numeric literal (raw text).
    Num(String),
    /// Computed key expression (`(expr):` when
    /// parenthesized, bare `expr:` otherwise;
    /// decompiler-emitted only — the parser never
    /// produces it).
    Computed {
        expr: Box<Expr>,
        parenthesized: bool,
    },
}

impl ObjectKey {
    /// The key's name text.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            ObjectKey::Ident(s) => s.as_str(),
            ObjectKey::Str(s) | ObjectKey::Num(s) => s,
            // Computed keys have no static name text.
            ObjectKey::Computed { .. } => "",
        }
    }
}

/// Expressions. Each variant names its Java counterpart.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// `null`. Mirrors `LiteralNullNode`.
    Null,
    /// `true` / `false`. Mirrors `LiteralBooleanNode`.
    Bool(bool),
    /// Numeric literal (raw text; int/uint/double split deferred to
    /// `ConstantEvaluator`). Mirrors `LiteralNumberNode`.
    Number(String),
    /// String literal. Mirrors `LiteralStringNode`.
    Str(String),
    /// `/re/flags` — fully lexed with `g/i/m/s/x` flag validation.
    /// Mirrors `LiteralRegExpNode`.
    Regex {
        pattern: String,
        flags: String,
    },
    /// `<tag …>…</tag>` / `<></>`. Mirrors `LiteralXMLNode` (`list` becomes
    /// the [`crate::xml::XmlDoc`] tree with `{…}` holes; `is_xmllist`
    /// becomes `is_list`). Embedded expressions keep their source form —
    /// the later pass wraps them in `[[ToXMLString]]`/`[[ToXMLAttrString]]`
    /// invokes.
    Xml {
        root: crate::xml::XmlDoc<Box<Expr>>,
        is_list: bool,
    },
    /// `new <T>[…]`. Mirrors `LiteralVectorNode`.
    Vector {
        ty: TypeRef,
        items: Vec<Expr>,
    },
    /// Wrappers with no surface syntax, inserted by later passes
    /// (`FlowAnalyzer`/`ConstantEvaluator`). Mirrors `BoxNode` /
    /// `CoerceNode` / `ToObjectNode`; constructors are provided so passes
    /// can build them, the text parser never emits them.
    Box(Box<Expr>),
    Coerce {
        expr: Box<Expr>,
        target: TypeRef,
    },
    ToObject(Box<Expr>),
    /// Lowered `for-in` test. Mirrors `HasNextNode` — the "Iterator" node
    /// (registers become plain locals). No surface syntax; built by the
    /// semantic pass from `StmtKind::ForIn`.
    Iterator(Iterator),
    /// Error-recovery placeholder for expressions. Mirrors
    /// `IdentifierErrorNode`.
    Error(String),
    /// `undefined` literal (decompiler `Lit::Undefined`). Source
    /// `undefined` parses as an identifier resolved against the
    /// builtin global; this kind exists only in synthesized /
    /// lowered trees, where it compiles to `pushundefined`.
    Undefined,
    /// `NaN` (number flavour; decompiler `Lit::NaN`, prints `NaN`).
    NaN,
    /// `NaN` (decimal flavour; decompiler `Lit::DecimalNaN`, prints
    /// `NaN`). Kept distinct from [`NaN`](Self::NaN) so lowering
    /// preserves the ABC constant kind; both print identically.
    DecimalNaN,
    /// Decimal literal (decompiler `Lit::Decimal`): the printed
    /// decimal text, verbatim. Distinct from [`Number`](Self::Number)
    /// (double/int flavours) so the decimal constant kind survives
    /// lowering.
    Decimal(String),
    /// `§§name(args)` pseudo-call for opcodes with no AS form
    /// (decompiler `§§findproperty`, `§§nextname`, `§§nextvalue`,
    /// `§§hasnext`, `§§checkfilter`, `§§dup`, `§§dupsrc`, `§§swap`,
    /// `§§pop`, `§§push`, `§§goto`, `§§strict`, `§§enumerate`,
    /// `§§enumeration`, `§§any`, `§§invalid`, …). `name` carries the
    /// full `§§…` spelling, which cannot reparse as an identifier;
    /// a printer emits it verbatim. Only synthesized / lowered
    /// trees carry it — the parser never emits it.
    PseudoCall {
        name: String,
        args: Vec<Expr>,
    },
    /// Opaque rendered expression text (decompiler
    /// `ExprKind::Opaque` escape hatch): a printer emits the text
    /// verbatim, so lowering must render it at its final precedence.
    /// Semantic and emitter passes treat it as an opaque value
    /// (`undefined`); only synthesized / lowered trees carry it.
    RawText(String),
    /// Decompiler placeholder for a construct with no AS
    /// source form (unresolved marker, not-decompiled
    /// marker): the payload is the marker text, emitted
    /// verbatim by a printer. Only synthesized / lowered
    /// trees carry it; compiled passes reject it like
    /// `RawText`.
    Placeholder(String),
    /// `[a, b]`. Mirrors `LiteralArrayNode`.
    Array(Vec<Expr>),
    /// `{k: v}`. Mirrors `LiteralObjectNode` + `LiteralFieldNode`.
    Object(Vec<(ObjectKey, Expr)>),
    /// `function (…) { … }` literal. Mirrors `FunctionCommonNode` used inline.
    Function(Box<FunctionDef>),
    /// `x`, `C::m`. Mirrors `IdentifierNode` (+`QualifiedIdentifierNode`,
    /// which now has its own [`Qualified`] shape below).
    Ident(Symbol),
    /// `this` / `super`. Mirrors `ThisExpressionNode` / `SuperExpressionNode`.
    This,
    Super,
    /// Member access. Mirrors `MemberExpressionNode` + `GetExpressionNode` /
    /// `SetExpressionNode` (get vs. set is decided by assignment context in
    /// later passes) with a [`Selector`] for the operator form
    /// (`.b`, `..b`, `.@b`, `.(c)`, `.<T>`, `[e]`, `ns::b`).
    Member {
        base: Box<Expr>,
        selector: Selector,
    },
    /// A qualified name in value position (`ns::b`, `@b`, `@[e]`).
    /// Mirrors `QualifiedIdentifierNode` + `QualifiedExpressionNode`.
    Qualified(Qualified),
    /// `f(args)`. Mirrors `CallExpressionNode` + `InvokeNode`.
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// `new C(args)`. Mirrors `CallExpressionNode` with `is_new`.
    New {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// `a = b` and compound assigns. Mirrors `BinaryExpressionNode`
    /// (assignment tokens) + `SetExpressionNode`.
    Assign {
        op: AssignOp,
        target: Box<Expr>,
        value: Box<Expr>,
    },
    /// Binary operator. Mirrors `BinaryExpressionNode`.
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// Unary operator. Mirrors `UnaryExpressionNode` + `IncrementNode`
    /// (`typeof` is `TYPEOF_TOKEN` in Java's unary switch).
    Unary {
        op: UnOp,
        operand: Box<Expr>,
    },
    /// `a ? b: c`. Mirrors `ConditionalExpressionNode`.
    Conditional {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    /// `(e)` / `(a, b)`. Mirrors `ParenExpressionNode` /
    /// `ParenListExpressionNode`.
    Paren(Vec<Expr>),
    /// `delete o.k`. Mirrors `DeleteExpressionNode`.
    Delete(Box<Expr>),
    /// `void e` (bare `void` becomes `void 0`, as in Java). Mirrors
    /// `UnaryExpressionNode` with `VOID_TOKEN`.
    Void(Box<Expr>),
    /// Coercion/type-test scaffolding: `x as T`, `x is T`, `x instanceof T`.
    /// The type is a [`TypeRef`] (mirrors `TypeExpressionNode`).
    As {
        value: Box<Expr>,
        ty: TypeRef,
    },
    Is {
        value: Box<Expr>,
        ty: TypeRef,
    },
    InstanceOf {
        value: Box<Expr>,
        ty: TypeRef,
    },
}

/// Assignment operators.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Eq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Caret,
    Shl,
    Shr,
    ShrU,
}

/// Binary operators.
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    EqEq,
    EqEqEq,
    BangEq,
    BangEqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Shl,
    Shr,
    ShrU,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    In,
    /// `a ?? b` null coalesce (decompiler-emitted ffdec form; the
    /// parser never produces it — synthesized trees only).
    NullCoalesce,
}

/// Unary operators (prefix, plus postfix `++`/`--`).
#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Plus,
    Not,
    BitNot,
    Typeof,
    PreInc,
    PreDec,
    PostInc,
    PostDec,
}

impl UnOp {
    /// Canonical operator spelling. Prefix operators spell
    /// their prefix text (`Typeof` includes the trailing
    /// space); postfix operators spell their suffix text
    /// (the caller places it after the operand).
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Neg => "-",
            Self::Plus => "+",
            Self::Not => "!",
            Self::BitNot => "~",
            Self::Typeof => "typeof ",
            Self::PreInc | Self::PostInc => "++",
            Self::PreDec | Self::PostDec => "--",
        }
    }
}
