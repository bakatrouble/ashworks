//! Member, name, and declaration nodes.

use super::expr::Expr;
use super::meta::MetaData;
use super::program::{Attrs, TypeExpression};
use super::stmt::Stmt;
use crate::lexer::Span;

/// A qualified name. Mirrors `QualifiedIdentifierNode` (`ns::name`) and
/// `QualifiedExpressionNode` (`@[expr]`, `ns::[expr]`, both `isAttribute`).
#[derive(Clone, Debug, PartialEq)]
pub struct Qualified {
    /// `ns` in `ns::name`, `(e)` in `(e)::name`; `None` for bare `@name`.
    pub qualifier: Option<Box<Expr>>,
    /// `name` in `ns::name` (or `*`); `None` when computed.
    pub name: Option<String>,
    /// `[e]` in `@[e]` / `ns::[e]`; `None` for plain names.
    pub computed: Option<Box<Expr>>,
    /// Leading `@` (attribute identifier).
    pub is_attr: bool,
}

/// A member selector. Mirrors `SelectorNode` (whose `DOT_TOKEN` /
/// `DOUBLEDOT_TOKEN` modes, `isAttribute` flag, and `Get/SetExpressionNode`
/// subclasses decide get-vs-set in later passes — here one struct).
#[derive(Clone, Debug, PartialEq)]
pub struct Selector {
    pub kind: SelectorKind,
    pub span: Span,
}

/// Selector shapes. Each maps onto `parsePropertyOperator` / `parseBrackets` /
/// `parseTemplatizedTypeExpression` / `filterOperator` in `Parser.java`.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectorKind {
    /// `.name` / `.*`. Mirrors `GetExpressionNode(IdentifierNode)`.
    Name(String),
    /// `[e]`. Mirrors the `Brackets` branch (`indexedMemberExpression`).
    Computed(Box<Expr>),
    /// `ns::name`, `(e)::name`, `@name`, `@ns::name`, `@[e]`, `ns::[e]`.
    /// Mirrors `QualifiedIdentifierNode` / `QualifiedExpressionNode`.
    Qualified(Qualified),
    /// `..sel`. Mirrors `SelectorNode` with `DOUBLEDOT_TOKEN` mode
    /// (descendants axis).
    Descendants(Box<SelectorKind>),
    /// `.(e, …)`. Mirrors `filterOperator` (which lowers to a
    /// `[[CheckFilterOperand]]` loop; kept structural here).
    Filter(Vec<Expr>),
    /// `.<T, …>`. Mirrors `ApplyTypeExprNode`
    /// (`parseTemplatizedTypeExpression`, `new Vector.<T>(…)` call form).
    ApplyType(Vec<TypeExpression>),
}

/// Lowered `for-in` loop test. Mirrors `HasNextNode` (whose
/// `objectRegister`/`indexRegister` pair become plain locals here — the
/// "Iterator" node). No surface syntax; the semantic pass builds it from
/// `Stmt::ForIn`.
#[derive(Clone, Debug, PartialEq)]
pub struct Iterator {
    pub object: Box<Expr>,
    pub index: Box<Expr>,
}

/// `class Name [extends Base] [implements I…] { … }`.
/// Mirrors `ClassDefinitionNode` + `ClassNameNode` + `InheritanceNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDef {
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: String,
    /// Source span of the name token. Diagnostics point at the name,
    /// like the reference (`Duplicate class definition` is at the name).
    pub name_span: Option<Span>,
    pub base: Option<TypeExpression>,
    pub interfaces: Vec<TypeExpression>,
    pub members: Vec<Stmt>,
    pub span: Span,
}

/// `interface Name [extends I…] { … }` (signatures plus tolerated
/// initializer blocks — the Java body is a general `parseBlock`).
/// Mirrors `InterfaceDefinitionNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceDef {
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: String,
    /// Source span of the name token (mirrors `ClassDef::name_span`).
    pub name_span: Option<Span>,
    pub bases: Vec<TypeExpression>,
    pub members: Vec<InterfaceMember>,
    pub span: Span,
}

/// One interface-body member.
#[derive(Clone, Debug, PartialEq)]
pub enum InterfaceMember {
    /// `function m(…): T;` (+ any attributes). Mirrors `FunctionSignatureNode`.
    Method {
        attrs: Attrs,
        /// `[...]` annotations in source order (mirrors `metaData`).
        metadata: Vec<MetaData>,
        name: Option<String>,
        /// Source span of the name token, when named.
        name_span: Option<Span>,
        /// Boxed: the signature carries the parameter list and the
        /// return-type span; boxing keeps the variant size in line
        /// with `Init`.
        sig: Box<FunctionSig>,
    },
    /// Instance-initializer block (`{ … }`), accepted like any block.
    Init(Vec<Stmt>),
}

/// `function [get|set] name(params): ret { body }` or `function(params)…`.
/// Mirrors `FunctionDefinitionNode` + `FunctionCommonNode` + `FunctionNameNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDef {
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: Option<String>,
    /// Source span of the name token (`None` for anonymous functions).
    /// Diagnostics point at the name, like the reference.
    pub name_span: Option<Span>,
    pub sig: FunctionSig,
    pub body: Option<Vec<Stmt>>,
    /// Span of the `}` closing the body (`None` for body-less declarations).
    /// The reference reports `Function does not return a value.` there.
    pub close_span: Option<Span>,
    pub is_getter: bool,
    pub is_setter: bool,
    pub span: Span,
}

/// Parameter list + return type. Mirrors `FunctionSignatureNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionSig {
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpression>,
    /// Warning position for a missing return-type annotation: the
    /// Java `FunctionSignatureNode` position minus two
    /// (`LintEvaluator.java:2026`, `node.getPosition()-2` where the
    /// position is the mark after `)`). `None` when a return type
    /// is present (or the producer did not record one).
    pub no_return_span: Option<Span>,
}

/// One formal parameter. Mirrors `ParameterNode` + `RestParameterNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    /// Source span of the parameter name (duplicate-parameter diagnostics
    /// point at the repeated name, like the reference).
    pub span: Span,
    pub ty: Option<TypeExpression>,
    pub default: Option<Expr>,
    pub rest: bool,
}

/// `var` / `const` declaration. Mirrors `VariableDefinitionNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct VarDef {
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`); every
    /// binding of the declaration carries the same list.
    pub metadata: Vec<MetaData>,
    pub is_const: bool,
    pub bindings: Vec<VarBinding>,
    pub span: Span,
}

/// One `name[: Type] [= init]`. Mirrors `VariableBindingNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct VarBinding {
    pub name: String,
    /// Source span of the binding name (duplicate-variable diagnostics
    /// point at the repeated name, like the reference).
    pub span: Span,
    pub ty: Option<TypeExpression>,
    pub init: Option<Expr>,
}
