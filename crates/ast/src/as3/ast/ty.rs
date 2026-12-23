//! Structured type references (`TypeRef`; design
//!  sections 2, 3.1).
//!
//! A written type is no longer a printed string: [`TypeKind::Named`]
//! carries the identifier path exactly as written (dotted segments
//! and `ns::` qualified steps as [`Symbol`]s), [`TypeKind::Apply`]
//! carries the `.<…>` arguments recursively, and `*`/`void`/recovery
//! are explicit kinds. [`TypeRef::qualified`] (and `Display`)
//! reproduce the historical printed form (`flash.display.Sprite`,
//! `Vector.<int>`, `*`) for diagnostics; [`TypeRef::printed`] is the
//! semantics print form (`,`-joined args, trailing `?`).

use super::name_ref::{QNameRef, TopLevelCommas, parse_qname_ref, split_apply};
use crate::as3::span::Span;
use ash_ids::Symbol;

/// A type in type position, with its source span and trailing `?`.
/// Mirrors `TypeExpressionNode` (which wraps the parsed type;
/// nullability mirrors its `nullable_annotation`).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TypeRef {
    pub kind: TypeKind,
    /// Trailing `?` (`String?`). Only parsed in annotation positions,
    /// never after `as`/`is`/`instanceof` (where `?` starts a ternary).
    pub nullable: bool,
    pub span: Span,
}

/// The shape of a [`TypeRef`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TypeKind {
    /// A written identifier path (`Foo`, `a.b.Foo`, `ns::Foo`),
    /// resolved later by the semantic pass.
    Named(QNameRef),
    /// `Vector.<T>` and friends.
    Apply {
        base: Box<TypeRef>,
        args: Vec<TypeRef>,
    },
    /// `*`.
    Any,
    /// `void`.
    Void,
    /// Error recovery (the parser's empty placeholder type).
    Error,
    /// Pre-rendered type text the structured kinds cannot
    /// represent (decompiler typeless / multiname-derived forms:
    /// runtime namespaces, computed name parts). Printed verbatim
    /// by [`TypeRef::qualified`]/[`TypeRef::head`]/
    /// [`TypeRef::printed`]; only synthesized / lowered trees
    /// carry it — the parser never emits it.
    Raw(String),
}

impl TypeRef {
    #[must_use]
    pub const fn new(kind: TypeKind, span: Span) -> Self {
        Self {
            kind,
            nullable: false,
            span,
        }
    }

    #[must_use]
    pub fn named(name: QNameRef, span: Span) -> Self {
        Self::new(TypeKind::Named(name), span)
    }

    /// A plain named type from one written name (`int`, `a.b.C`
    /// dotted text). `*`, `void`, and `` map to the explicit kinds,
    /// matching the historical string forms.
    #[must_use]
    pub fn simple(name: impl Into<Symbol>, span: Span) -> Self {
        let name = name.into();
        match name.as_str() {
            "*" => Self::any(span),
            "void" => Self::void(span),
            "" => Self::error(span),
            text => Self::named(QNameRef::from_dotted(text), span),
        }
    }

    #[must_use]
    pub const fn any(span: Span) -> Self {
        Self::new(TypeKind::Any, span)
    }

    #[must_use]
    pub const fn void(span: Span) -> Self {
        Self::new(TypeKind::Void, span)
    }

    #[must_use]
    pub const fn error(span: Span) -> Self {
        Self::new(TypeKind::Error, span)
    }

    /// Pre-rendered type text (see [`TypeKind::Raw`]).
    #[must_use]
    pub fn raw(text: impl Into<String>, span: Span) -> Self {
        Self::new(TypeKind::Raw(text.into()), span)
    }

    /// Spanless [`any`](Self::any) for hand-built trees.
    #[must_use]
    pub fn any_spanless() -> Self {
        Self::any(Span::ZERO)
    }

    /// Spanless [`void`](Self::void) for hand-built trees.
    #[must_use]
    pub fn void_spanless() -> Self {
        Self::void(Span::ZERO)
    }

    /// Spanless [`error`](Self::error) for hand-built trees.
    #[must_use]
    pub fn error_spanless() -> Self {
        Self::error(Span::ZERO)
    }

    /// Spanless [`named`](Self::named) for hand-built trees.
    #[must_use]
    pub fn named_spanless(name: QNameRef) -> Self {
        Self::named(name, Span::ZERO)
    }

    /// Spanless [`simple`](Self::simple) for hand-built trees.
    #[must_use]
    pub fn simple_spanless(name: impl Into<Symbol>) -> Self {
        Self::simple(name, Span::ZERO)
    }

    /// Spanless [`from_printed`](Self::from_printed) for hand-built trees.
    #[must_use]
    pub fn from_printed_spanless(text: &str) -> Self {
        Self::from_printed(text, Span::ZERO)
    }

    /// Spanless [`raw`](Self::raw) for hand-built trees.
    #[must_use]
    pub fn raw_spanless(text: impl Into<String>) -> Self {
        Self::raw(text, Span::ZERO)
    }

    #[must_use]
    pub fn apply(base: TypeRef, args: Vec<TypeRef>, span: Span) -> Self {
        Self::new(
            TypeKind::Apply {
                base: Box::new(base),
                args,
            },
            span,
        )
    }

    /// Parse a printed type form (`Vector.<int>`, `a.b.C`, `ns::T`,
    /// `*`, `void`, `T?`): the boundary constructor for printed
    /// strings held by catalog/string tables nearby.
    #[must_use]
    pub fn from_printed(text: &str, span: Span) -> Self {
        let (text, nullable) = match text.strip_suffix('?') {
            Some(rest) => (rest.trim_end(), true),
            None => (text, false),
        };
        let mut ty = match text {
            "*" => Self::any(span),
            "void" => Self::void(span),
            "" => Self::error(span),
            _ => match split_apply(text) {
                Some((head, args)) => {
                    let base = Self::from_printed(head.trim(), span);
                    let args = args
                        .split_top_level_commas()
                        .into_iter()
                        .map(|a| Self::from_printed(a.trim(), span))
                        .collect();
                    Self::apply(base, args, span)
                }
                None => Self::named(parse_qname_ref(text), span),
            },
        };
        ty.nullable = nullable;
        ty
    }

    /// The head path (no apply arguments) as a [`QNameRef`].
    #[must_use]
    pub const fn head_named(&self) -> Option<&QNameRef> {
        match &self.kind {
            TypeKind::Named(name) => Some(name),
            TypeKind::Apply { base, .. } => base.head_named(),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_star(&self) -> bool {
        matches!(self.kind, TypeKind::Any)
    }

    /// `*` or the recovery placeholder (historical `is_any`).
    #[must_use]
    pub const fn is_any(&self) -> bool {
        matches!(self.kind, TypeKind::Any | TypeKind::Error)
    }

    #[must_use]
    pub const fn is_void(&self) -> bool {
        matches!(self.kind, TypeKind::Void)
    }

    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self.kind, TypeKind::Error)
    }

    /// `true` for an apply form (`Vector.<T>`).
    #[must_use]
    pub const fn is_apply(&self) -> bool {
        matches!(self.kind, TypeKind::Apply { .. })
    }

    /// Apply arguments (`&[]` for non-apply forms).
    #[must_use]
    pub fn args(&self) -> &[TypeRef] {
        match &self.kind {
            TypeKind::Apply { args, .. } => args,
            _ => &[],
        }
    }

    /// `true` for a plain (unapplied) single-segment name (`int`).
    #[must_use]
    pub fn is_name(&self, name: &str) -> bool {
        matches!(&self.kind, TypeKind::Named(q) if q.is_simple())
            && self
                .head_named()
                .is_some_and(|q| q.last().is_some_and(|s| s.as_str() == name))
    }

    /// `true` when the head path prints exactly `name` (apply
    /// arguments ignored, mirroring the historical `type_head`
    /// comparisons).
    #[must_use]
    pub fn head_is(&self, name: &str) -> bool {
        self.head() == name
    }

    /// Last named segment of the head path.
    #[must_use]
    pub fn last_segment(&self) -> Option<Symbol> {
        self.head_named().and_then(QNameRef::last)
    }

    /// Number of named segments in the head path.
    #[must_use]
    pub fn segment_count(&self) -> usize {
        self.head_named().map_or(0, QNameRef::segment_count)
    }

    /// `true` when the head path is dotted or qualified
    /// (contains a `.` or `::` separator).
    #[must_use]
    pub fn is_dotted(&self) -> bool {
        self.segment_count() > 1
    }

    /// `true` when the head path carries a `::` step.
    #[must_use]
    pub fn has_qualified(&self) -> bool {
        self.head_named().is_some_and(QNameRef::has_qualified)
    }

    /// `true` for a bare single-segment head (`Foo`, `Vector`),
    /// apply arguments aside.
    #[must_use]
    pub fn is_simple_name(&self) -> bool {
        self.head_named().is_some_and(QNameRef::is_simple)
    }

    /// Head equality plus argument equality (spans inside the
    /// arguments participate, mirroring the historical derived
    /// `PartialEq` over `(base, args)`).
    #[must_use]
    pub fn same_head_and_arguments(&self, other: &Self) -> bool {
        self.head() == other.head() && self.args() == other.args()
    }

    /// The dotted/apply print form (`Vector.<Vector.<int>>`), the
    /// historical [`TypeRef::qualified`] text. `Display` delegates
    /// here.
    #[must_use]
    pub fn qualified(&self) -> String {
        match &self.kind {
            TypeKind::Named(name) => name.to_string(),
            TypeKind::Apply { base, args } => {
                let inner: Vec<String> = args.iter().map(TypeRef::qualified).collect();
                format!("{}.<{}>", base.qualified(), inner.join(", "))
            }
            TypeKind::Any => "*".to_string(),
            TypeKind::Void => "void".to_string(),
            TypeKind::Error => String::new(),
            TypeKind::Raw(text) => text.clone(),
        }
    }

    /// Head print form without apply arguments (the historical
    /// `type_head` result): the dotted/qualified path text.
    #[must_use]
    pub fn head(&self) -> String {
        match &self.kind {
            TypeKind::Named(name) => name.to_string(),
            TypeKind::Apply { base, .. } => base.head(),
            TypeKind::Any => "*".to_string(),
            TypeKind::Void => "void".to_string(),
            TypeKind::Error => String::new(),
            TypeKind::Raw(text) => text.clone(),
        }
    }

    /// Head path with `::` steps dotted (`a.b::C` → `a.b.C`).
    #[must_use]
    pub fn head_dotted(&self) -> String {
        match self.head_named() {
            Some(name) => name.dotted(),
            None => self.head(),
        }
    }

    /// Semantics printed form: apply arguments joined with `,`
    /// (no space) and a trailing `?` for nullable (mirrors the
    /// historical semantics `print_ty`).
    #[must_use]
    pub fn printed(&self) -> String {
        let mut out = match &self.kind {
            TypeKind::Named(name) => name.to_string(),
            TypeKind::Apply { base, args } => {
                let inner: Vec<String> = args.iter().map(TypeRef::printed).collect();
                format!("{}.<{}>", base.printed(), inner.join(","))
            }
            TypeKind::Any => "*".to_string(),
            TypeKind::Void => "void".to_string(),
            TypeKind::Error => String::new(),
            TypeKind::Raw(text) => text.clone(),
        };
        if self.nullable {
            out.push('?');
        }
        out
    }
}

impl std::fmt::Display for TypeRef {
    /// The historical printed form ([`TypeRef::qualified`]).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.qualified())
    }
}
