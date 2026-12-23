//! Hand-built-node support impls kept out of `member.rs` for the
//! layout cap: identity-insensitive equality for interface members
//! (the `id` field is node identity, not content) alongside the
//! spanless constructors for synthesized trees.

use super::UNNUMBERED_NODE;
use super::attrs::Attrs;
use super::expr::Expr;
use super::member::{
    ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, Param, Qualified, Selector,
    SelectorKind, VarBinding, VarDef,
};
use super::meta::MetaData;
use super::stmt::Stmt;
use super::ty::TypeRef;
use crate::as3::span::Span;
use ash_ids::Symbol;

impl PartialEq for InterfaceMember {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Method {
                    attrs: a_attrs,
                    metadata: a_meta,
                    name: a_name,
                    name_span: a_span,
                    sig: a_sig,
                    is_getter: a_get,
                    is_setter: a_set,
                    ..
                },
                Self::Method {
                    attrs: b_attrs,
                    metadata: b_meta,
                    name: b_name,
                    name_span: b_span,
                    sig: b_sig,
                    is_getter: b_get,
                    is_setter: b_set,
                    ..
                },
            ) => {
                a_attrs == b_attrs
                    && a_meta == b_meta
                    && a_name == b_name
                    && a_span == b_span
                    && a_sig == b_sig
                    && a_get == b_get
                    && a_set == b_set
            }
            (Self::Init(a), Self::Init(b)) => a == b,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------
// Spanless hand-build constructors for synthesized trees. Every
// constructor leaves `id` unnumbered and `span` at [`Span::ZERO`]
// (the synthetic marker); `with_*` builders consume and return
// `Self` so synthesis sites chain without spelling all fields.
// Parsed trees never take these paths — the parser fills spans and
// the numbering pass assigns ids.
// ---------------------------------------------------------------------

impl FunctionSig {
    /// Signature from parameters + return type (no missing-return
    /// lint anchor).
    #[must_use]
    pub fn new(params: Vec<Param>, return_type: Option<TypeRef>) -> Self {
        Self {
            params,
            return_type,
            no_return_span: None,
        }
    }
}

impl Param {
    /// Bare parameter (no type, no default, not rest).
    #[must_use]
    pub fn new(name: Symbol) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            name,
            span: Span::ZERO,
            ty: None,
            default: None,
            rest: false,
        }
    }

    #[must_use]
    pub fn with_type(mut self, ty: Option<TypeRef>) -> Self {
        self.ty = ty;
        self
    }

    #[must_use]
    pub fn with_default(mut self, default: Option<Expr>) -> Self {
        self.default = default;
        self
    }

    #[must_use]
    pub fn with_rest_parameter(mut self, rest: bool) -> Self {
        self.rest = rest;
        self
    }
}

impl VarBinding {
    /// Bare binding (no type, no initializer).
    #[must_use]
    pub fn new(name: Symbol) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            name,
            span: Span::ZERO,
            ty: None,
            init: None,
        }
    }

    #[must_use]
    pub fn with_type(mut self, ty: Option<TypeRef>) -> Self {
        self.ty = ty;
        self
    }

    #[must_use]
    pub fn with_init(mut self, init: Option<Expr>) -> Self {
        self.init = init;
        self
    }
}

impl VarDef {
    /// `var`/`const` declaration over `bindings` (no attrs/metadata).
    #[must_use]
    pub fn new(is_const: bool, bindings: Vec<VarBinding>) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            attrs: Attrs::default(),
            metadata: Vec::new(),
            is_const,
            bindings,
            span: Span::ZERO,
        }
    }

    #[must_use]
    pub fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, metadata: Vec<MetaData>) -> Self {
        self.metadata = metadata;
        self
    }
}

impl FunctionDef {
    /// Plain function (no body, no attrs/metadata).
    #[must_use]
    pub fn new(name: Option<Symbol>, sig: FunctionSig) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            attrs: Attrs::default(),
            metadata: Vec::new(),
            name,
            name_span: None,
            sig,
            body: None,
            close_span: None,
            is_getter: false,
            is_setter: false,
            span: Span::ZERO,
        }
    }

    /// `function get name(…)` (no body).
    #[must_use]
    pub fn new_getter(name: Symbol, sig: FunctionSig) -> Self {
        Self {
            is_getter: true,
            ..Self::new(Some(name), sig)
        }
    }

    /// `function set name(…)` (no body).
    #[must_use]
    pub fn new_setter(name: Symbol, sig: FunctionSig) -> Self {
        Self {
            is_setter: true,
            ..Self::new(Some(name), sig)
        }
    }

    #[must_use]
    pub fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, metadata: Vec<MetaData>) -> Self {
        self.metadata = metadata;
        self
    }

    #[must_use]
    pub fn with_statements(mut self, body: Vec<Stmt>) -> Self {
        self.body = Some(body);
        self
    }
}

impl ClassDef {
    /// Class over `members` (no superclass/interfaces/attrs).
    #[must_use]
    pub fn new(name: Symbol, members: Vec<Stmt>) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            attrs: Attrs::default(),
            metadata: Vec::new(),
            name,
            name_span: None,
            base: None,
            interfaces: Vec::new(),
            members,
            span: Span::ZERO,
        }
    }

    #[must_use]
    pub fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, metadata: Vec<MetaData>) -> Self {
        self.metadata = metadata;
        self
    }

    #[must_use]
    pub fn with_base(mut self, base: Option<TypeRef>) -> Self {
        self.base = base;
        self
    }

    #[must_use]
    pub fn with_interfaces(mut self, interfaces: Vec<TypeRef>) -> Self {
        self.interfaces = interfaces;
        self
    }
}

impl InterfaceDef {
    /// Interface over `members` (no bases/attrs).
    #[must_use]
    pub fn new(name: Symbol, members: Vec<InterfaceMember>) -> Self {
        Self {
            id: UNNUMBERED_NODE,
            attrs: Attrs::default(),
            metadata: Vec::new(),
            name,
            name_span: None,
            bases: Vec::new(),
            members,
            span: Span::ZERO,
        }
    }

    #[must_use]
    pub fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, metadata: Vec<MetaData>) -> Self {
        self.metadata = metadata;
        self
    }

    #[must_use]
    pub fn with_bases(mut self, bases: Vec<TypeRef>) -> Self {
        self.bases = bases;
        self
    }
}

impl InterfaceMember {
    /// Plain interface method (no attrs/metadata).
    #[must_use]
    pub fn method(name: Option<Symbol>, sig: FunctionSig) -> Self {
        Self::accessor(name, sig, false, false)
    }

    /// Interface getter `function get name(…);`.
    #[must_use]
    pub fn getter(name: Symbol, sig: FunctionSig) -> Self {
        Self::accessor(Some(name), sig, true, false)
    }

    /// Interface setter `function set name(…);`.
    #[must_use]
    pub fn setter(name: Symbol, sig: FunctionSig) -> Self {
        Self::accessor(Some(name), sig, false, true)
    }

    fn accessor(name: Option<Symbol>, sig: FunctionSig, getter: bool, setter: bool) -> Self {
        Self::Method {
            id: UNNUMBERED_NODE,
            attrs: Attrs::default(),
            metadata: Vec::new(),
            name,
            name_span: None,
            sig: Box::new(sig),
            is_getter: getter,
            is_setter: setter,
        }
    }
}

impl Selector {
    /// Spanless selector for synthesized member chains.
    #[must_use]
    pub fn spanless(kind: SelectorKind) -> Self {
        Self {
            kind,
            span: Span::ZERO,
        }
    }
}

impl Qualified {
    /// `name` in value position (no qualifier, not an attribute).
    #[must_use]
    pub fn named(name: Symbol) -> Self {
        Self {
            qualifier: None,
            name: Some(name),
            computed: None,
            is_attr: false,
        }
    }

    /// `@name` attribute identifier.
    #[must_use]
    pub fn attr(name: Symbol) -> Self {
        Self {
            qualifier: None,
            name: Some(name),
            computed: None,
            is_attr: true,
        }
    }

    /// Computed qualified name (`@[e]` when `is_attr`, else `ns::[e]`
    /// with the qualifier supplied by the caller afterwards).
    #[must_use]
    pub fn computed(expr: Expr, is_attr: bool) -> Self {
        Self {
            qualifier: None,
            name: None,
            computed: Some(Box::new(expr)),
            is_attr,
        }
    }
}
