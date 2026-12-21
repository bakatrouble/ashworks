//! Member, name, and declaration nodes.

use super::attrs::Attrs;
use super::expr::Expr;
use super::meta::MetaData;
use super::stmt::Stmt;
use super::ty::TypeRef;
use crate::as3::span::Span;
use ash_ids::{NodeId, Symbol};

/// A qualified name. Mirrors `QualifiedIdentifierNode` (`ns::name`) and
/// `QualifiedExpressionNode` (`@[expr]`, `ns::[expr]`, both `isAttribute`).
#[derive(Clone, Debug, PartialEq)]
pub struct Qualified {
    /// `ns` in `ns::name`, `(e)` in `(e)::name`; `None` for bare `@name`.
    pub qualifier: Option<Box<Expr>>,
    /// `name` in `ns::name` (or `*`); `None` when computed.
    pub name: Option<Symbol>,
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
/// `parseTemplatizedTypeRef` / `filterOperator` in `Parser.java`.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectorKind {
    /// `.name` / `.*`. Mirrors `GetExpressionNode(IdentifierNode)`.
    Name(Symbol),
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
    /// (`parseTemplatizedTypeRef`, `new Vector.<T>(…)` call form).
    ApplyType(Vec<TypeRef>),
    /// `?.sel` optional chaining (decompiler-emitted ffdec form;
    /// the parser never produces it — synthesized trees only, like
    /// `PseudoCall`). Wraps the guarded selector step.
    NullCond(Box<SelectorKind>),
}

/// Lowered `for-in` loop test. Mirrors `HasNextNode` (whose
/// `objectRegister`/`indexRegister` pair become plain locals here — the
/// "Iterator" node). No surface syntax; the semantic pass builds it from
/// `StmtKind::ForIn`.
#[derive(Clone, Debug, PartialEq)]
pub struct Iterator {
    pub object: Box<Expr>,
    pub index: Box<Expr>,
}

/// `class Name [extends Base] [implements I…] { … }`.
/// Mirrors `ClassDefinitionNode` + `ClassNameNode` + `InheritanceNode`.
/// `id` is the per-file node id assigned by the post-parse numbering
/// pass (equality ignores it, like [`super::Expr`]).
#[derive(Clone)]
pub struct ClassDef {
    pub id: NodeId,
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: Symbol,
    /// Source span of the name token. Diagnostics point at the name,
    /// like the reference (`Duplicate class definition` is at the name).
    pub name_span: Option<Span>,
    pub base: Option<TypeRef>,
    pub interfaces: Vec<TypeRef>,
    pub members: Vec<Stmt>,
    pub span: Span,
}

impl PartialEq for ClassDef {
    fn eq(&self, other: &Self) -> bool {
        self.attrs == other.attrs
            && self.metadata == other.metadata
            && self.name == other.name
            && self.name_span == other.name_span
            && self.base == other.base
            && self.interfaces == other.interfaces
            && self.members == other.members
            && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for ClassDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClassDef")
            .field("attrs", &self.attrs)
            .field("metadata", &self.metadata)
            .field("name", &self.name)
            .field("name_span", &self.name_span)
            .field("base", &self.base)
            .field("interfaces", &self.interfaces)
            .field("members", &self.members)
            .field("span", &self.span)
            .finish()
    }
}

/// `interface Name [extends I…] { … }` (signatures plus tolerated
/// initializer blocks — the Java body is a general `parseBlock`).
/// Mirrors `InterfaceDefinitionNode`.
#[derive(Clone)]
pub struct InterfaceDef {
    pub id: NodeId,
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: Symbol,
    /// Source span of the name token (mirrors `ClassDef::name_span`).
    pub name_span: Option<Span>,
    pub bases: Vec<TypeRef>,
    pub members: Vec<InterfaceMember>,
    pub span: Span,
}

impl PartialEq for InterfaceDef {
    fn eq(&self, other: &Self) -> bool {
        self.attrs == other.attrs
            && self.metadata == other.metadata
            && self.name == other.name
            && self.name_span == other.name_span
            && self.bases == other.bases
            && self.members == other.members
            && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for InterfaceDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InterfaceDef")
            .field("attrs", &self.attrs)
            .field("metadata", &self.metadata)
            .field("name", &self.name)
            .field("name_span", &self.name_span)
            .field("bases", &self.bases)
            .field("members", &self.members)
            .field("span", &self.span)
            .finish()
    }
}

/// One interface-body member. `Method::id` is the per-file node id
/// (equality ignores it, like [`FunctionDef`]; `Debug` still prints
/// it — identity is visible in dumps but not content).
#[derive(Clone, Debug)]
pub enum InterfaceMember {
    /// `function m(…): T;` (+ any attributes). Mirrors `FunctionSignatureNode`.
    ///
    /// Accessor kind lives here (`is_getter`/`is_setter`, as on
    /// [`FunctionDef`]) — never in [`Attrs`]: the attribute list
    /// carries modifiers and namespace qualifiers only, so a
    /// hand-built interface method cannot disagree with itself
    /// about whether it is a getter.
    Method {
        id: NodeId,
        attrs: Attrs,
        /// `[...]` annotations in source order (mirrors `metaData`).
        metadata: Vec<MetaData>,
        name: Option<Symbol>,
        /// Source span of the name token, when named.
        name_span: Option<Span>,
        /// Boxed: the signature carries the parameter list and the
        /// return-type span; boxing keeps the variant size in line
        /// with `Init`.
        sig: Box<FunctionSig>,
        /// `function get name(…)` accessor.
        is_getter: bool,
        /// `function set name(…)` accessor.
        is_setter: bool,
    },
    /// Instance-initializer block (`{ … }`), accepted like any block.
    Init(Vec<Stmt>),
}

/// `function [get|set] name(params): ret { body }` or `function(params)…`.
/// Mirrors `FunctionDefinitionNode` + `FunctionCommonNode` + `FunctionNameNode`.
#[derive(Clone)]
pub struct FunctionDef {
    pub id: NodeId,
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`).
    pub metadata: Vec<MetaData>,
    pub name: Option<Symbol>,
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

impl PartialEq for FunctionDef {
    fn eq(&self, other: &Self) -> bool {
        self.attrs == other.attrs
            && self.metadata == other.metadata
            && self.name == other.name
            && self.name_span == other.name_span
            && self.sig == other.sig
            && self.body == other.body
            && self.close_span == other.close_span
            && self.is_getter == other.is_getter
            && self.is_setter == other.is_setter
            && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for FunctionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionDef")
            .field("attrs", &self.attrs)
            .field("metadata", &self.metadata)
            .field("name", &self.name)
            .field("name_span", &self.name_span)
            .field("sig", &self.sig)
            .field("body", &self.body)
            .field("close_span", &self.close_span)
            .field("is_getter", &self.is_getter)
            .field("is_setter", &self.is_setter)
            .field("span", &self.span)
            .finish()
    }
}

/// Parameter list + return type. Mirrors `FunctionSignatureNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionSig {
    pub params: Vec<Param>,
    pub return_type: Option<TypeRef>,
    /// Warning position for a missing return-type annotation: the
    /// Java `FunctionSignatureNode` position minus two
    /// (`LintEvaluator.java:2026`, `node.getPosition()-2` where the
    /// position is the mark after `)`). `None` when a return type
    /// is present (or the producer did not record one).
    pub no_return_span: Option<Span>,
}

/// One formal parameter. Mirrors `ParameterNode` + `RestParameterNode`.
#[derive(Clone)]
pub struct Param {
    pub id: NodeId,
    pub name: Symbol,
    /// Source span of the parameter name (duplicate-parameter diagnostics
    /// point at the repeated name, like the reference).
    pub span: Span,
    pub ty: Option<TypeRef>,
    pub default: Option<Expr>,
    pub rest: bool,
}

impl PartialEq for Param {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.span == other.span
            && self.ty == other.ty
            && self.default == other.default
            && self.rest == other.rest
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for Param {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Param")
            .field("name", &self.name)
            .field("span", &self.span)
            .field("ty", &self.ty)
            .field("default", &self.default)
            .field("rest", &self.rest)
            .finish()
    }
}

/// `var` / `const` declaration. Mirrors `VariableDefinitionNode`.
#[derive(Clone)]
pub struct VarDef {
    pub id: NodeId,
    pub attrs: Attrs,
    /// `[...]` annotations in source order (mirrors `metaData`); every
    /// binding of the declaration carries the same list.
    pub metadata: Vec<MetaData>,
    pub is_const: bool,
    pub bindings: Vec<VarBinding>,
    pub span: Span,
}

impl PartialEq for VarDef {
    fn eq(&self, other: &Self) -> bool {
        self.attrs == other.attrs
            && self.metadata == other.metadata
            && self.is_const == other.is_const
            && self.bindings == other.bindings
            && self.span == other.span
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for VarDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VarDef")
            .field("attrs", &self.attrs)
            .field("metadata", &self.metadata)
            .field("is_const", &self.is_const)
            .field("bindings", &self.bindings)
            .field("span", &self.span)
            .finish()
    }
}

/// One `name[: Type] [= init]`. Mirrors `VariableBindingNode`.
#[derive(Clone)]
pub struct VarBinding {
    pub id: NodeId,
    pub name: Symbol,
    /// Source span of the binding name (duplicate-variable diagnostics
    /// point at the repeated name, like the reference).
    pub span: Span,
    pub ty: Option<TypeRef>,
    pub init: Option<Expr>,
}

impl PartialEq for VarBinding {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.span == other.span
            && self.ty == other.ty
            && self.init == other.init
    }
}

#[expect(
    clippy::missing_fields_in_debug,
    reason = "id is node identity, not content (mirrors PartialEq)"
)]
impl std::fmt::Debug for VarBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VarBinding")
            .field("name", &self.name)
            .field("span", &self.span)
            .field("ty", &self.ty)
            .field("init", &self.init)
            .finish()
    }
}
