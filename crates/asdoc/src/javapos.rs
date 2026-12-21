//! Java `Node.pos()` derivation for initializer
//! expressions (`NodeFactory` position assignment; see
//! `paramdefault` module docs).

use ash_asc_parser::ast::{Expr, ExprKind, FunctionDef, Selector, SelectorKind, UnOp};

use crate::constdefault::is_numeric_literal;

/// Whether a callee is the bare identifier `trace` (no
/// receiver); see `paramdefault` for the omitted-trace rule.
pub(crate) fn is_bare_trace(callee: &Expr) -> bool {
    matches!(&callee.kind, ExprKind::Ident(name) if name == "trace")
}

/// Java `Node.pos()` derivation for an initializer expression
/// (`NodeFactory` position assignment; probed positions in
///): binary/conditional take the
/// left/condition position, member expressions the selector
/// position, calls the callee position, `new` the constructor
/// position, casts/assignments the value/target position,
/// unary operators the token after the operand
/// (`Parser.java:2786,2797` passes `positionOfMark()`), and a
/// bare `trace(…)` call the positionless empty statement
/// (offset 0).
pub(crate) fn java_pos(src: &str, expr: &Expr) -> usize {
    match &expr.kind {
        ExprKind::Call { callee, .. } if is_bare_trace(callee) => 0,
        ExprKind::Call { callee, .. } | ExprKind::New { callee, .. } => java_pos(src, callee),
        ExprKind::Member { selector, .. } => selector_pos(src, selector),
        ExprKind::Binary { left, .. } => java_pos(src, left),
        ExprKind::Conditional { cond, .. } => java_pos(src, cond),
        ExprKind::Paren(items) => items
            .first()
            .map_or(expr.span.offset, |first| java_pos(src, first)),
        // Signed numeric literals fold into the literal node
        // (`NodeFactory.java:2257-2268`), keeping its position.
        ExprKind::Unary { op, operand }
            if matches!(op, UnOp::Neg | UnOp::Plus) && is_numeric_literal(operand) =>
        {
            java_pos(src, operand)
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Void(operand)
        | ExprKind::Delete(operand)
        | ExprKind::Box(operand)
        | ExprKind::ToObject(operand) => next_token_offset(src, operand.span.end()),
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => java_pos(src, value),
        ExprKind::Assign { target, .. } => java_pos(src, target),
        ExprKind::Coerce { expr, .. } => java_pos(src, expr),
        ExprKind::Function(fun) => fn_lit_pos(src, fun, expr.span.offset),
        _ => expr.span.offset,
    }
}

/// Java position of a function-literal node: the name when
/// named (`Parser.java:1711`); otherwise the signature node
/// position — the `void` token for `void` returns (the parse
/// result signature leaves the mark there,
/// `Parser.java:5436-5440`), else the token after the
/// signature (the body brace; probed).
fn fn_lit_pos(src: &str, fun: &FunctionDef, fallback: usize) -> usize {
    if let Some(name_span) = &fun.name_span {
        return name_span.offset;
    }
    match &fun.sig.return_type {
        Some(rt) if rt.is_void() => rt.span.offset,
        Some(rt) => next_token_offset(src, rt.span.end()),
        None => fun
            .sig
            .no_return_span
            .map_or(fallback, |span| next_token_offset(src, span.offset + 2)),
    }
}

/// Java position of a member selector: the selector
/// identifier (the port span starts at the `.`/`..` operator).
fn selector_pos(src: &str, selector: &Selector) -> usize {
    selector_kind_pos(src, &selector.kind, selector.span.offset)
}

fn selector_kind_pos(src: &str, kind: &SelectorKind, base: usize) -> usize {
    match kind {
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => base + 1,
        SelectorKind::Computed(inner) => java_pos(src, inner),
        SelectorKind::Qualified(_) => base,
        SelectorKind::Descendants(inner) | SelectorKind::NullCond(inner) => {
            selector_kind_pos(src, inner, base + 2)
        }
        SelectorKind::Filter(items) => items.first().map_or(base, |first| java_pos(src, first)),
    }
}

/// Offset of the next token at or after `from` (whitespace and
/// comments skipped), mirroring the scanner mark the parser
/// passes for unary-expression positions.
fn next_token_offset(src: &str, from: usize) -> usize {
    let bytes = src.as_bytes();
    let mut i = from.min(bytes.len());
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let rest = &src[i..];
        if let Some(stripped) = rest.strip_prefix("//") {
            match stripped.find('\n') {
                Some(nl) => i += rest.len() - stripped.len() + nl + 1,
                None => return bytes.len(),
            }
        } else if let Some(end) = rest.find("*/").filter(|_| rest.starts_with("/*")) {
            i += end + 2;
        } else {
            return i;
        }
    }
}
