// SPDX-License-Identifier: LGPL-3.0-or-later
//! Display-text name parsing: the IR carries pre-rendered name
//! texts (member/lex/slot displays, type names); lowering parses
//! the plain shapes into structured asc nodes and leaves the
//! rest to raw-text fallbacks at the call site.

use ash_ast::as3::ast::{Expr, ExprKind, Qualified, Selector, SelectorKind};
use ash_ids::Symbol;

use crate::flash::identifiers_deobfuscation::print::print_type_text;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::ir::TypeExpr;

pub use crate::graph::token_render::as3_parsed_expr as parsed_expr;

/// Display text for a declaration type (Java
/// `TypeItem` printing: fully-qualified names in the
/// print context's list shorten to the last segment).
#[must_use]
pub fn declared_type_name(fully_qualified_names: &[DottedChain], ty: &TypeExpr) -> String {
    fn shorten(ctx_fqn: &[DottedChain], name: &str) -> String {
        let dotted = name.replace("::", ".");
        let dotted = dotted.trim_end_matches('.');
        let chain = DottedChain::parse_no_suffix(Some(dotted));
        let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
        print_type_text(&mut used, None, true, &chain, ctx_fqn)
    }
    let name = ty.as_str();
    // UNKNOWN prints unbounded (Java `AVM2Code.java:2309`).
    if name.contains("--UNKNOWN--") {
        return "*".to_string();
    }
    if let Some(open) = name.find('<')
        && name.ends_with('>')
    {
        let inner = &name[open + 1..name.len() - 1];
        let head = &name[..open];
        let sep = if head.ends_with('.') { "." } else { "" };
        return format!(
            "{}{}<{}>",
            shorten(fully_qualified_names, head),
            sep,
            shorten(fully_qualified_names, inner)
        );
    }
    shorten(fully_qualified_names, name)
}

/// Whether `text` is one plain identifier segment (`ident`, `*`).
#[must_use]
pub fn is_plain_segment(text: &str) -> bool {
    !text.is_empty()
        && (text == "*"
            || text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$'))
}

/// Qualified-name parse (`ns::name`, `@name`, `ns::[e]`, `@[e]`).
fn qualified_parse(text: &str) -> Option<Qualified> {
    let (is_attr, rest) = match text.strip_prefix('@') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if let Some((qualifier, name)) = rest.split_once("::") {
        if qualifier.is_empty() {
            return None;
        }
        let qualifier_expr = name_expr(qualifier).unwrap_or_else(|| {
            parsed_expr(qualifier)
                .unwrap_or_else(|| Expr::spanless(ExprKind::Placeholder(qualifier.to_string())))
        });
        if let Some(computed) = computed_name_expr(name) {
            return Some(Qualified {
                qualifier: Some(Box::new(qualifier_expr)),
                name: None,
                computed: Some(Box::new(computed)),
                is_attr,
            });
        }
        if is_plain_segment(name) {
            return Some(Qualified {
                qualifier: Some(Box::new(qualifier_expr)),
                name: Some(Symbol::intern(name)),
                computed: None,
                is_attr,
            });
        }
        return None;
    }
    if let Some(computed) = computed_name_expr(rest) {
        return Some(Qualified {
            qualifier: None,
            name: None,
            computed: Some(Box::new(computed)),
            is_attr,
        });
    }
    if is_plain_segment(rest) {
        return Some(Qualified {
            qualifier: None,
            name: Some(Symbol::intern(rest)),
            computed: None,
            is_attr: true,
        });
    }
    None
}

/// `[inner]` computed-name part as an expression (structured when
/// the inner text parses as a name, raw text otherwise).
pub(crate) fn computed_name_expr(text: &str) -> Option<Expr> {
    let inner = text.strip_prefix('[')?.strip_suffix(']')?;
    Some(name_expr(inner).unwrap_or_else(|| {
        parsed_expr(inner)
            .unwrap_or_else(|| Expr::spanless(ExprKind::Placeholder(inner.to_string())))
    }))
}

/// A pre-rendered name text as a structured asc expression:
/// `this`/`super`, plain identifiers, dotted chains, `ns::name`,
/// `@name`, `ns::[e]`. `None` when the text is not a plain shape
/// (callers fall back to raw text, which prints it verbatim).
#[must_use]
pub fn name_expr(text: &str) -> Option<Expr> {
    match text {
        "" => None,
        "this" => Some(Expr::spanless(ExprKind::This)),
        "super" => Some(Expr::spanless(ExprKind::Super)),
        _ if text.contains("::") || text.starts_with('@') => qualified_parse(text)
            .map(ExprKind::Qualified)
            .map(Expr::spanless),
        _ if text.contains('.') => {
            let segments: Vec<&str> = text.split('.').collect();
            if !segments.iter().all(|seg| is_plain_segment(seg)) {
                return None;
            }
            let mut iter = segments.into_iter();
            let first = iter.next()?;
            let mut expr = Expr::spanless(ExprKind::Ident(Symbol::intern(first)));
            for seg in iter {
                expr = Expr::spanless(ExprKind::Member {
                    base: Box::new(expr),
                    selector: Selector::spanless(SelectorKind::Name(Symbol::intern(seg))),
                });
            }
            Some(expr)
        }
        _ if is_plain_segment(text) => Some(Expr::spanless(ExprKind::Ident(Symbol::intern(text)))),
        _ => parsed_expr(text),
    }
}

/// Member display text (after a base) as a selector kind:
/// `.name` / `.*` forms for `dot`, `[e]` / `::name` suffix forms
/// for the non-dot shape. `None` falls back to raw text.
#[must_use]
pub fn member_selector(display: &str, dot: bool) -> Option<SelectorKind> {
    if dot {
        if display.contains("::") || display.starts_with('@') {
            return qualified_parse(display).map(SelectorKind::Qualified);
        }
        if is_plain_segment(display)
            || (!display.is_empty() && !display.contains([' ', '[', ']', '(', ')', '"', '\'', '@']))
        {
            return Some(SelectorKind::Name(Symbol::intern(display)));
        }
        return None;
    }
    if let Some(computed) = computed_name_expr(display) {
        return Some(SelectorKind::Computed(Box::new(computed)));
    }
    None
}

pub use crate::graph::token_render::as3_type_ref as type_ref;
