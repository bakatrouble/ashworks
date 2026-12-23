//! Statement nodes.

use super::UNNUMBERED_NODE;
use super::attrs::Attrs;
use super::expr::Expr;
use super::member::{ClassDef, FunctionDef, InterfaceDef, Param, VarDef};
use super::program::Import;
use crate::as3::ast::MetaData;
use crate::as3::span::Span;
use ash_ids::{NodeId, Symbol};

/// A statement with its per-file [`NodeId`] (assigned by the post-parse
/// numbering pass, `crate::as3::visit::number_nodes`; hand-built statements carry
/// [`UNNUMBERED_NODE`]). Equality and `Debug` ignore `id`, mirroring
/// [`Expr`]: identity is not content. Mirrors the `Expr` shape.
#[derive(Clone)]
pub struct Stmt {
    pub id: NodeId,
    pub kind: StmtKind,
}

impl PartialEq for Stmt {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Stmt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stmt").field("kind", &self.kind).finish()
    }
}

impl Stmt {
    /// Wrap a statement kind as an unnumbered statement (the numbering
    /// pass rewrites `id` in place).
    #[must_use]
    pub fn new(kind: StmtKind) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            kind,
        }
    }
}

/// Statement shapes. Each variant names its Java counterpart.
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// `{ … }`. Mirrors `BlockNode`.
    Block(Vec<Stmt>),
    /// `;`. Mirrors `EmptyStatementNode`.
    Empty,
    /// Expression used as a statement. Mirrors `ExpressionStatementNode`
    /// (Java: `ListNode` with `ItemNode`).
    Expr(Expr),
    /// `var/const …`. Mirrors `VariableDefinitionNode`.
    Var(VarDef),
    /// `function …` declaration. Mirrors `FunctionDefinitionNode`.
    Function(FunctionDef),
    /// `class …` declaration. Mirrors `ClassDefinitionNode`.
    Class(ClassDef),
    /// `interface …` declaration. Mirrors `InterfaceDefinitionNode`.
    Interface(InterfaceDef),
    /// `if (c) a [else b]`. Mirrors `IfStatementNode`.
    If {
        cond: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    /// `while (c) body`. Mirrors `WhileStatementNode`.
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    /// `do body while (c);`. Mirrors `DoStatementNode`.
    DoWhile {
        body: Box<Stmt>,
        cond: Expr,
    },
    /// `for (init; cond; step) body` and `for (x in obj)` /
    /// `for each (x in obj)`. Mirrors `ForStatementNode`.
    For {
        init: Option<ForInit>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Box<Stmt>,
    },
    ForIn {
        each: bool,
        binding: ForInBinding,
        target: Expr,
        body: Box<Stmt>,
    },
    /// `switch (v) { case … / default … }`. Mirrors `SwitchStatementNode`.
    Switch {
        scrutinee: Expr,
        cases: Vec<Case>,
    },
    /// `try b catch (…) b [finally b]`. Mirrors `TryStatementNode` +
    /// `CatchClauseNode` + `FinallyClauseNode`.
    Try {
        body: Box<Stmt>,
        catches: Vec<Catch>,
        finally: Option<Box<Stmt>>,
    },
    /// `return [v];`. Mirrors `ReturnStatementNode`. `span` is the
    /// `return` keyword position: the reference debug position for a
    /// bare return (`checkFeature(ReturnStatementNode)` sets it before
    /// the flushing `Return` op).
    Return {
        expr: Option<Expr>,
        span: Span,
    },
    /// `break [label];` / `continue [label];`.
    /// Mirrors `BreakStatementNode` / `ContinueStatementNode`. `span` is
    /// the keyword-end position the reference caret points at
    /// (`Target of break statement was not found.`).
    Break {
        label: Option<Symbol>,
        span: Span,
    },
    Continue {
        label: Option<Symbol>,
        span: Span,
    },
    /// `throw v;`. Mirrors `ThrowStatementNode`.
    Throw(Expr),
    /// `label: stmt`. Mirrors `LabeledStatementNode`.
    Labeled {
        label: Symbol,
        body: Box<Stmt>,
    },
    /// `import …` at script level (outside `package`).
    Import(Import),
    /// `include "file";` — kept as a path, not expanded.
    /// Mirrors `IncludeDirectiveNode`.
    Include(String),
    /// `use namespace N;` — parsed, resolution deferred.
    /// Mirrors `UseDirectiveNode`. The span marks the path start
    /// (single-segment uses point at the name, like the reference).
    UseNamespace {
        name: Symbol,
        span: Span,
    },
    /// `super(args);` as a statement. Mirrors `SuperStatementNode`
    /// (`span` is the `super` keyword, for debug-line placement).
    SuperCall {
        args: Vec<Expr>,
        span: Span,
    },
    /// `with (obj) body` — parsed, scope handling deferred.
    /// Mirrors `WithStatementNode`.
    With {
        target: Expr,
        body: Box<Stmt>,
    },
    /// `default xml namespace = e;`. Mirrors `DefaultXMLNamespaceNode`.
    DefaultXmlNamespace(Expr),
    /// `namespace N [= v]` / `config namespace N`.
    /// Mirrors `NamespaceDefinitionNode` + `ConfigNamespaceDefinitionNode`
    /// (the `config` spelling is a contextual attribute on the same
    /// production in `Parser.parseNamespaceDefinition`).
    NamespaceDef {
        attrs: Attrs,
        /// `[...]` annotations in source order (mirrors `metaData`);
        /// the reference evaluator attaches none of them to the
        /// namespace trait/slot.
        metadata: Vec<MetaData>,
        name: Symbol,
        /// Source span of the name token (mirrors `ClassDef::name_span`).
        name_span: Option<Span>,
        value: Option<Expr>,
        is_config: bool,
        span: Span,
    },
    /// `use precision 34`, `use rounding UP`, `use id arg, …` (the
    /// non-namespace `use` form). Mirrors `PragmaNode` (the item list) whose
    /// items mirror `UsePragmaNode`/`PragmaExpressionNode`; the
    /// `precision`/`rounding`/`numeric` specializations
    /// (`UsePrecisionNode`/`UseRoundingNode`/`UseNumericNode`) are left for
    /// the semantic pass to distinguish by item name.
    UsePragma(Vec<PragmaItem>),
    /// Symbols imported from already-compiled ABC (no surface syntax; built
    /// by the `abc` crate's `AbcParser` bridge). Mirrors the four `Binary*`
    /// nodes (`BinaryProgramNode`, `BinaryClassDefNode`,
    /// `BinaryFunctionDefinitionNode`, `BinaryInterfaceDefinitionNode`).
    BinaryDef(BinaryDef),
    /// Error-recovery placeholder (the chumsky parser reports a positioned
    /// `ParseError` instead of recovering). Mirrors `ErrorNode` /
    /// `ListErrorNode` as statements.
    Error(String),
    /// Opaque rendered statement text (decompiler `Stmt::Text` /
    /// `ScriptEnd` / `CapturedDecl`): one complete rendered
    /// statement without its trailing `;` (statement termination is
    /// canonicalized by the printer, as for every statement). A
    /// printer emits the text verbatim. Only synthesized / lowered
    /// trees carry it — the parser never emits it, and compiled
    /// passes ignore it.
    RawText(String),
    /// Decompiler placeholder statement for a construct
    /// with no AS source form: the payload is the marker
    /// text, emitted verbatim (statement termination is
    /// canonicalized by the printer). Only synthesized /
    /// lowered trees carry it.
    Placeholder(String),
    /// Standalone `//` comment line (decompiler `Stmt::Comment`):
    /// the full comment text including the `//` prefix. Parsed
    /// source comments live in the trivia side table instead; this
    /// kind exists only in synthesized / lowered trees so a comment
    /// with no following node (end of body) stays representable.
    Comment(String),
}

/// `for` initializer: either a `var` binding or an expression.
#[derive(Clone, Debug, PartialEq)]
pub enum ForInit {
    Var(VarDef),
    Expr(Expr),
}

/// `for (x in …)` target binding.
#[derive(Clone, Debug, PartialEq)]
pub enum ForInBinding {
    Var(VarDef),
    Expr(Expr),
}

/// One `case v: …` / `default: …` arm. Mirrors `CaseLabelNode`.
/// `id` mirrors [`Stmt::id`]; equality and `Debug` ignore it.
#[derive(Clone)]
pub struct Case {
    pub id: NodeId,
    pub value: Option<Expr>,
    pub body: Vec<Stmt>,
}

impl PartialEq for Case {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.body == other.body
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Case {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Case")
            .field("value", &self.value)
            .field("body", &self.body)
            .finish()
    }
}

impl Case {
    /// Unnumbered hand-built arm (`value: None` for `default:`).
    #[must_use]
    pub fn new(value: Option<Expr>, body: Vec<Stmt>) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            value,
            body,
        }
    }
}

/// One `use`-pragma item (`precision 34`, `rounding UP`, `id [arg]`).
/// Mirrors `PragmaExpressionNode` + `UsePragmaNode` (identifier + argument).
#[derive(Clone, Debug, PartialEq)]
pub struct PragmaItem {
    pub name: Symbol,
    pub arg: Option<PragmaArg>,
}

/// A pragma-item argument (`true`/`false`/number/string/identifier).
/// Mirrors the `pragma_item_argument` alternatives in `parsePragmaItem`.
#[derive(Clone, Debug, PartialEq)]
pub enum PragmaArg {
    Bool(bool),
    Number(String),
    Str(String),
    Ident(Symbol),
}

/// ABC-imported symbol definitions (no surface syntax in the text frontend).
/// Mirrors the four `Binary*Node` files, produced by `AbcParser`.
#[derive(Clone, Debug, PartialEq)]
pub enum BinaryDef {
    /// Mirrors `BinaryProgramNode`.
    Program,
    /// Mirrors `BinaryClassDefNode`.
    ClassDef { name: Symbol },
    /// Mirrors `BinaryFunctionDefinitionNode`.
    FunctionDef { name: Option<Symbol> },
    /// Mirrors `BinaryInterfaceDefinitionNode`.
    InterfaceDef { name: Symbol },
}

/// One `catch (name[: Type]) { … }` clause. Mirrors `CatchClauseNode`.
/// `id` mirrors [`Stmt::id`]; equality and `Debug` ignore it.
#[derive(Clone)]
pub struct Catch {
    pub id: NodeId,
    pub param: Param,
    pub body: Box<Stmt>,
}

impl PartialEq for Catch {
    fn eq(&self, other: &Self) -> bool {
        self.param == other.param && self.body == other.body
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Catch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Catch")
            .field("param", &self.param)
            .field("body", &self.body)
            .finish()
    }
}

impl Catch {
    /// Unnumbered hand-built clause around `param` and `body`.
    #[must_use]
    pub fn new(param: Param, body: Box<Stmt>) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            param,
            body,
        }
    }
}
