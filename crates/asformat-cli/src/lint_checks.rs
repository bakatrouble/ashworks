//! The four AST-shape rule checks, as free functions over the
//! options/diagnostic sink so the walker in `lint_ast` stays a
//! pure traversal. Each mirrors the Royale node visitor of the
//! same name (see `lint_ast` module docs for the directness
//! semantics that fall out of mirroring).

use crate::lint::{Diagnostic, LintOptions, RuleId};
use crate::lint_suppress::Suppressions;
use crate::lint_tokens::object_key_span;
use asc_frontend::ast::{BinOp, Expr, ExprKind, ObjectKey, UnOp};
use asc_frontend::lexer::{Span, Token, TokenKind};
use std::collections::HashMap;

/// Usable `typeof` results, Royale's `ValidTypeofRule` set.
const VALID_TYPEOF: [&str; 7] = [
    "boolean",
    "function",
    "number",
    "object",
    "string",
    "xml",
    "undefined",
];

/// Push a finding at `span`, unless the rule is disabled or
/// linting is suppressed at `suppressed_at` — the node's start
/// offset, per Royale's node-visitor nearest-preceding-tag test
/// (see `lint_suppress`). The diagnostic position and the
/// suppression point differ for `no-duplicate-keys` (key token vs
/// object literal) and `valid-typeof` (string literal vs the
/// equality expression).
fn push_diag(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    rule: RuleId,
    span: Span,
    suppressed_at: usize,
    message: String,
) {
    if opts.is_enabled(rule) && !suppressions.suppressed_at(suppressed_at) {
        out.push(Diagnostic::at(rule, span, message));
    }
}

/// `no-if-boolean`: the `if` condition is directly a boolean
/// literal node. The suppression point is the `if` keyword (the
/// node Royale's visitor sees), recovered as the nearest `if`
/// token before the condition — for a directly-boolean condition
/// no other `if` token can intervene between keyword and literal.
pub(crate) fn check_if_boolean(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    cond: &Expr,
) {
    if let ExprKind::Bool(value) = cond.kind {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoIfBoolean,
            cond.span,
            if_keyword_offset(toks, cond),
            format!("Condition is always '{value}'"),
        );
    }
}

fn if_keyword_offset(toks: &[Token], cond: &Expr) -> usize {
    toks.iter()
        .rev()
        .find(|tok| tok.span.offset < cond.span.offset && matches!(tok.kind, TokenKind::KwIf))
        .map_or(cond.span.offset, |tok| tok.span.offset)
}

/// `unsafe-negation` on a binary `in`, plus `valid-typeof` on any
/// equality operator. Called for every `Binary` node; the
/// `is`/`instanceof` spellings of unsafe negation go through
/// [`check_unsafe_negation`] from the walker.
pub(crate) fn check_binary(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    expr: &Expr,
    op: BinOp,
    left: &Expr,
    right: &Expr,
) {
    if op == BinOp::In {
        check_unsafe_negation(opts, out, suppressions, expr.span, left);
    }
    check_valid_typeof(opts, out, suppressions, expr.span, op, left, right);
}

/// `!x in y` / `!x is T` / `!x instanceof T`: the operator's left
/// operand is directly a logical-not unary node.
pub(crate) fn check_unsafe_negation(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    span: Span,
    left: &Expr,
) {
    if is_logical_not(left) {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::UnsafeNegation,
            span,
            span.offset,
            "Must not use negation on left side of in, is, and instanceof operators. \
             Did you mean to use parentheses?"
                .to_string(),
        );
    }
}

/// `typeof x == "…"` (either side, any equality operator): the
/// string literal must be a possible `typeof` result.
fn check_valid_typeof(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    node_span: Span,
    op: BinOp,
    left: &Expr,
    right: &Expr,
) {
    if !matches!(
        op,
        BinOp::EqEq | BinOp::BangEq | BinOp::EqEqEq | BinOp::BangEqEq
    ) {
        return;
    }
    let other = if is_typeof(left) {
        right
    } else if is_typeof(right) {
        left
    } else {
        return;
    };
    if let ExprKind::Str(value) = &other.kind
        && !VALID_TYPEOF.contains(&value.as_str())
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::ValidTypeof,
            other.span,
            node_span.offset,
            format!("String '{value}' is not a valid result for typeof operator"),
        );
    }
}

/// `no-duplicate-keys`: repeats among identifier/string keys
/// (numeric keys do not participate, as in Royale); each repeat
/// occurrence is flagged at its key token, recovered from the
/// token stream because `ObjectKey` carries no span.
pub(crate) fn check_object(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    obj: &Expr,
    fields: &[(ObjectKey, Expr)],
) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (key, _) in fields {
        if let ObjectKey::Ident(name) | ObjectKey::Str(name) = key {
            let count = counts.entry(name.as_str()).or_insert(0);
            if *count > 0 {
                let span = object_key_span(toks, obj.span, name, *count).unwrap_or(obj.span);
                push_diag(
                    opts,
                    out,
                    suppressions,
                    RuleId::NoDuplicateKeys,
                    span,
                    obj.span.offset,
                    format!("Object literal contains duplicate key '{name}'"),
                );
            }
            *count += 1;
        }
    }
}

fn is_logical_not(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Unary { op: UnOp::Not, .. })
}

fn is_typeof(expr: &Expr) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Unary {
            op: UnOp::Typeof,
            ..
        }
    )
}
