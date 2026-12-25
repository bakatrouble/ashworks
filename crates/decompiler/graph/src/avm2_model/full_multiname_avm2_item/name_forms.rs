// SPDX-License-Identifier: LGPL-3.0-or-later
//! Printed-name normalizations for `FullMultinameAVM2Item` (split of
//! `append` for the layout limit): reserved words after `.` and
//! implicit-`this` namespace qualifiers.

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind};
use ash_ids::Symbol;
use ffdec_swf::identifiers::valid::is_reserved_word;

/// A reserved word printed as a `§word§` escape, without the escape.
///
/// After `.` such a word is a plain property name (`x.default`
/// parses and compiles); the escape is for declarations.
pub(super) fn escaped_reserved_word(local_name: &str) -> Option<&str> {
    let word = local_name.strip_prefix('§')?.strip_suffix('§')?;
    (is_reserved_word(word, true) && word.chars().all(|c| c.is_ascii_alphabetic())).then_some(word)
}

/// `this.ns` as a namespace qualifier prints as `ns`: a qualifier
/// must be a plain name (`a.this.ns::b` does not parse), and a
/// class-scope namespace resolves without the receiver.
pub(super) fn strip_implicit_this(expr: As3Expr) -> As3Expr {
    match expr.kind {
        As3ExprKind::Member {
            base,
            selector:
                Selector {
                    kind: SelectorKind::Name(name),
                    ..
                },
        } if is_this(&base) => As3Expr::spanless(As3ExprKind::Ident(name)),
        As3ExprKind::Placeholder(text)
            if text
                .strip_prefix("this.")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(is_identifier_char)) =>
        {
            let rest = text.strip_prefix("this.").unwrap_or(&text);
            As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(rest)))
        }
        kind => As3Expr { kind, ..expr },
    }
}

/// Java regex `^0|[1-9][0-9]*$` (note: alternation, so a
/// leading `0` alone also matches).
pub(super) fn is_unsigned_decimal(text: &str) -> bool {
    if text.starts_with('0') {
        return true;
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if ('1'..='9').contains(&first) => chars.all(|ch| ch.is_ascii_digit()),
        _ => false,
    }
}

fn is_this(expr: &As3Expr) -> bool {
    matches!(expr.kind, As3ExprKind::This)
        || matches!(&expr.kind, As3ExprKind::Ident(name) if name.as_str() == "this")
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}
