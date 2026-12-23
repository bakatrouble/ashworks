// SPDX-License-Identifier: LGPL-3.0-or-later
//! Qualified-name expression builders for
//! `FullMultinameAVM2Item` printing (split for the
//! layout limit).

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Qualified};
use ash_ids::Symbol;

/// One qualified-name expression from parts.
pub(super) fn qualified_expr(
    qualifier: Option<As3Expr>,
    name: Option<Symbol>,
    computed: Option<As3Expr>,
    is_attr: bool,
) -> As3Expr {
    As3Expr::spanless(As3ExprKind::Qualified(Qualified {
        qualifier: qualifier.map(Box::new),
        name,
        computed: computed.map(Box::new),
        is_attr,
    }))
}

/// Name form of an indexed multiname: a plain symbol, or a
/// computed bracket expression (unsigned-decimal and
/// quoted-string names in square brackets).
pub(super) enum NameForm {
    Plain(Symbol),
    Computed(As3Expr),
}

/// Combined qualifier for runtime namespace + prefix
/// (both present prints `a::b::name` via one nested
/// qualified qualifier).
pub(super) fn combined_qualifier(ns: Option<As3Expr>, prefix: Option<As3Expr>) -> Option<As3Expr> {
    match (ns, prefix) {
        (None, other) => other,
        (Some(one), None) => Some(one),
        (Some(one), Some(two)) => match two.kind {
            As3ExprKind::Ident(name) => {
                Some(As3Expr::spanless(As3ExprKind::Qualified(Qualified {
                    qualifier: Some(Box::new(one)),
                    name: Some(name),
                    computed: None,
                    is_attr: false,
                })))
            }
            other => Some(As3Expr::spanless(As3ExprKind::Qualified(Qualified {
                qualifier: Some(Box::new(one)),
                name: None,
                computed: Some(Box::new(As3Expr::spanless(other))),
                is_attr: false,
            }))),
        },
    }
}
