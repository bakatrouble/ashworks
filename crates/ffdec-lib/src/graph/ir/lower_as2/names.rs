// SPDX-License-Identifier: LGPL-3.0-or-later
//! Display-text name parsing: the IR carries pre-rendered name
//! texts (member/lex/slot displays); lowering parses the plain
//! shapes into structured AS2 nodes and leaves the rest to
//! raw-text fallbacks at the call site.

use ash_as2::tokens::Keyword;
use ash_ast::as2::ast::{ConstantKind, Expr, ExprKind};
use ash_ast::as2::span::{Span, Spanned};

use crate::graph::ir::lower::names::is_plain_segment;

pub use crate::graph::token_render::as2_parsed_expr as parsed_expr;

/// Splice a parsed null-conditional display onto `base`
/// (leftmost identifier rides the `NullConditional`).
fn splice_null_onto(base: Expr, parsed: Expr) -> Option<Expr> {
    match parsed.value {
        ExprKind::Constant(ConstantKind::Identifier(seg)) => {
            Some(Expr::null_conditional(base, seg))
        }
        ExprKind::Field(object, field) => {
            let spliced = splice_null_onto(base, *object)?;
            Some(Spanned::new(
                Span::default(),
                ExprKind::Field(Box::new(spliced), field),
            ))
        }
        _ => None,
    }
}

/// Splice a parsed member-display expression onto `base`
/// by replacing its leftmost identifier leaf.
fn splice_onto(base: Expr, parsed: Expr) -> Option<Expr> {
    match parsed.value {
        ExprKind::Constant(ConstantKind::Identifier(_)) => Some(base),
        ExprKind::Field(object, field) => {
            let spliced = splice_onto(base, *object)?;
            Some(Spanned::new(
                Span::default(),
                ExprKind::Field(Box::new(spliced), field),
            ))
        }
        _ => None,
    }
}

/// Whether `text` prints in dot form (`Field` with a string
/// child): plain identifier shape and not an AS2 keyword (the
/// printer's own dot-form rule).
fn is_dot_segment(text: &str) -> bool {
    // Lexer identifier shape `[_$A-Za-z][_$A-Za-z0-9]*`.
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first == '_' || first == '$' || first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
        && Keyword::from_text(text).is_none()
}

/// A pre-rendered name text as a structured AS2 expression:
/// `this`/`super`, plain identifiers, dotted chains. `None`
/// when the text is not a plain shape (callers fall back to
/// raw text, which prints it verbatim).
#[must_use]
pub fn name_expr(text: &str) -> Option<Expr> {
    match text {
        "" => None,
        "this" | "super" => Some(Expr::ident(text)),
        _ if text.contains('.') => {
            let segments: Vec<&str> = text.split('.').collect();
            if !segments.iter().all(|seg| is_dot_segment(seg)) {
                return parsed_expr(text);
            }
            let mut iter = segments.into_iter();
            let first = iter.next()?;
            let mut expr = Expr::ident(first);
            for seg in iter {
                expr = Expr::field(expr, seg);
            }
            Some(expr)
        }
        _ if is_plain_segment(text) && is_dot_segment(text) => Some(Expr::ident(text)),
        _ => parsed_expr(text),
    }
}

/// Append a member display text to `base` as a `Field` chain
/// (`.name` form): plain segment or dotted chain (`a.b`).
/// `None` falls back to raw text at the call site.
#[must_use]
pub fn member_field(base: Expr, display: &str) -> Option<Expr> {
    if is_dot_segment(display) {
        return Some(Expr::field(base, display));
    }
    if display.contains('.') {
        let segments: Vec<&str> = display.split('.').collect();
        if segments.iter().all(|seg| is_dot_segment(seg)) {
            let mut expr = base;
            for seg in segments {
                expr = Expr::field(expr, seg);
            }
            return Some(expr);
        }
    }
    splice_onto(base, parsed_expr(display)?)
}

/// Append a null-conditional display text to `base` (`?.name`
/// form, dotted chains continue as `Field`s): the first segment
/// rides the `NullConditional` node, the rest are plain fields.
/// `None` falls back to raw text at the call site.
#[must_use]
pub fn null_cond_field(base: Expr, display: &str) -> Option<Expr> {
    let segments: Vec<&str> = display.split('.').collect();
    if segments.is_empty() || !segments.iter().all(|seg| is_dot_segment(seg)) {
        return splice_null_onto(base, parsed_expr(display)?);
    }
    let mut iter = segments.into_iter();
    let first = iter.next()?;
    let mut expr = Expr::null_conditional(base, first);
    for seg in iter {
        expr = Expr::field(expr, seg);
    }
    Some(expr)
}

/// Splice a lowered name expression onto `base` as a dot chain
/// (`base.name`, dotted names fold segment by segment). The
/// name must be a plain identifier/string constant or a `Field`
/// chain of them (the shapes `name_expr` produces). `None`
/// falls back to raw text at the call site.
#[must_use]
pub fn field_over(base: Expr, name: Expr) -> Option<Expr> {
    match name.value {
        ExprKind::Constant(ConstantKind::Identifier(seg) | ConstantKind::String(seg))
            if is_dot_segment(&seg) =>
        {
            Some(Expr::field(base, seg))
        }
        ExprKind::Field(object, field) => {
            let ExprKind::Constant(ConstantKind::String(seg)) = field.value else {
                return None;
            };
            if !is_dot_segment(&seg) {
                return None;
            }
            let inner = field_over(base, *object)?;
            Some(Expr::field(inner, seg))
        }
        _ => None,
    }
}
