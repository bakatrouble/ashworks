// SPDX-License-Identifier: LGPL-3.0-or-later
//! Display-text name parsing: the IR carries pre-rendered name
//! texts (member/lex/slot displays); lowering parses the plain
//! shapes into structured AS2 nodes and leaves the rest to
//! raw-text fallbacks at the call site.

use ash_ast::as2::ast::Expr;
use ash_as2::tokens::Keyword;

use crate::ir::lower::names::is_plain_segment;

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
                return None;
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
        _ => None,
    }
}

/// Append a member display text to `base` as a `Field` chain
/// (`.name` form): plain segment or dotted chain (`a.b`).
/// `None` falls back to raw text at the call site.
#[expect(dead_code, reason = "used by the constructs slice")]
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
    None
}
