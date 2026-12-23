//! Spanless builder helpers for hand-built (synthesized) trees:
//! the expression and metadata counterparts to the declaration
//! constructors in [`super::construct`]. Every helper leaves the
//! node unnumbered with a zero span; synthesized trees print by
//! structure through `ash-print`.

use super::expr::{Expr, ExprKind};
use super::member::{Qualified, Selector, SelectorKind};
use super::meta::{MetaData, MetaItem};
use crate::as3::span::Span;
use ash_ids::Symbol;

impl Expr {
    /// Identifier expression (`x`).
    #[must_use]
    pub fn ident(name: impl Into<Symbol>) -> Self {
        Self::spanless(ExprKind::Ident(name.into()))
    }

    /// String literal (decoded value; the printer re-escapes).
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Self::spanless(ExprKind::Str(value.into()))
    }

    /// Numeric literal (raw spelling, e.g. `0xff0000`, `42`).
    #[must_use]
    pub fn number(raw: impl Into<String>) -> Self {
        Self::spanless(ExprKind::Number(raw.into()))
    }

    /// Boolean literal.
    #[must_use]
    pub fn boolean(value: bool) -> Self {
        Self::spanless(ExprKind::Bool(value))
    }

    /// `null` literal.
    #[must_use]
    pub fn null() -> Self {
        Self::spanless(ExprKind::Null)
    }

    /// `.name` member access on `base`.
    #[must_use]
    pub fn member_name(base: Expr, name: impl Into<Symbol>) -> Self {
        Self::spanless(ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(SelectorKind::Name(name.into())),
        })
    }

    /// Dotted chain (`a.b.C`) folded into nested member access;
    /// empty segments (or an empty text) degrade to a verbatim
    /// placeholder expression so odd carrier text still prints.
    #[must_use]
    pub fn dotted(text: &str) -> Self {
        let mut segments = text.split('.');
        let Some(first) = segments.next().filter(|s| !s.is_empty()) else {
            return Self::spanless(ExprKind::Placeholder(text.to_string()));
        };
        let mut expr = Self::ident(first);
        for seg in segments {
            if seg.is_empty() {
                return Self::spanless(ExprKind::Placeholder(text.to_string()));
            }
            expr = Self::member_name(expr, seg);
        }
        expr
    }

    /// `base.ns::name` qualified member access (e.g.
    /// `style.mx_internal::setLocalStyle`).
    #[must_use]
    pub fn member_qualified(base: Expr, qualifier: &str, name: impl Into<Symbol>) -> Self {
        Self::spanless(ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(SelectorKind::Qualified(Qualified {
                qualifier: Some(Box::new(Self::ident(qualifier))),
                name: Some(name.into()),
                computed: None,
                is_attr: false,
            })),
        })
    }

    /// Call expression `callee(args)`.
    #[must_use]
    pub fn call(callee: Expr, args: Vec<Expr>) -> Self {
        Self::spanless(ExprKind::Call {
            callee: Box::new(callee),
            args,
        })
    }

    /// Parenthesized expression `(e)`.
    #[must_use]
    pub fn paren(expr: Expr) -> Self {
        Self::spanless(ExprKind::Paren(vec![expr]))
    }
}

impl MetaItem {
    /// `key=value` item (value is the decoded metadata text).
    #[must_use]
    pub fn key_value(key: impl Into<Symbol>, value: impl Into<String>) -> Self {
        Self {
            key: Some(key.into()),
            value: value.into(),
        }
    }

    /// Bare positional item (value is the decoded metadata text).
    #[must_use]
    pub fn positional(value: impl Into<String>) -> Self {
        Self {
            key: None,
            value: value.into(),
        }
    }
}

impl MetaData {
    /// Spanless synthesized annotation (`[id(items…)]`).
    #[must_use]
    pub fn new(id: impl Into<Symbol>, items: Vec<MetaItem>) -> Self {
        Self {
            id: id.into(),
            items,
            span: Span::ZERO,
        }
    }
}
