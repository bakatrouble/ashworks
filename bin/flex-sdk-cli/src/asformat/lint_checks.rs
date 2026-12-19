//! AST-shape rule checks (Royale visitor mirrors; see
//! `lint_ast` module docs) as free functions over the
//! options/diagnostic sink. Naming-pattern checks live in
//! `lint_naming`.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId};
use crate::asformat::lint_suppress::Suppressions;
use crate::asformat::lint_tokens::object_key_span;
use asc_frontend::ast::{BinOp, Case, Expr, ExprKind, Import, ObjectKey, UnOp};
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
pub(crate) fn push_diag(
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
    toks: &[Token],
    op: BinOp,
    left: &Expr,
    right: &Expr,
) {
    // The binary node's span starts at its left operand, so the
    // left span stands in for the (unpassed) node span.
    if op == BinOp::In {
        check_unsafe_negation(opts, out, suppressions, left.span, left);
    }
    check_valid_typeof(opts, out, suppressions, left.span, op, left, right);
    check_boolean_equality(opts, out, suppressions, left.span, op, left, right);
    check_strict_equality(opts, out, suppressions, toks, op, left, right);
}

/// `no-boolean-equality`: `==`/`!=` (never `===`/`!==`) against a
/// directly-boolean literal operand, either side — Royale flags
/// each boolean operand separately, at the operand.
fn check_boolean_equality(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    node_span: Span,
    op: BinOp,
    left: &Expr,
    right: &Expr,
) {
    if !matches!(op, BinOp::EqEq | BinOp::BangEq) {
        return;
    }
    for side in [left, right] {
        if matches!(side.kind, ExprKind::Bool(_)) {
            push_diag(
                opts,
                out,
                suppressions,
                RuleId::NoBooleanEquality,
                side.span,
                node_span.offset,
                "Must simplify statement to remove redundant comparison with true or false"
                    .to_string(),
            );
        }
    }
}

/// `strict-equality`: every loose `==`/`!=` (Royale's token
/// visitor fires per operator token; here the binary node's
/// operator token span is recovered from the token stream, and
/// the suppression point is the token, as for token rules).
fn check_strict_equality(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    op: BinOp,
    left: &Expr,
    right: &Expr,
) {
    let (kind, required) = match op {
        BinOp::EqEq => (TokenKind::EqEq, "==="),
        BinOp::BangEq => (TokenKind::BangEq, "!=="),
        _ => return,
    };
    let Some(span) = equality_operator_span(toks, left, right, &kind) else {
        return;
    };
    let found = match kind {
        TokenKind::EqEq => "==",
        _ => "!=",
    };
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::StrictEquality,
        span,
        span.offset,
        format!("Must use {required} instead of {found}"),
    );
}

fn equality_operator_span(
    toks: &[Token],
    left: &Expr,
    right: &Expr,
    kind: &TokenKind,
) -> Option<Span> {
    toks.iter()
        .find(|tok| {
            &tok.kind == kind
                && tok.span.offset >= left.span.end()
                && tok.span.offset < right.span.offset
        })
        .map(|tok| tok.span)
}

/// `no-trace`: a bare `trace(...)` call — the callee is directly
/// the identifier `trace` (member calls like `obj.trace()` have
/// a member callee and are not flagged, mirroring Royale's
/// parent-is-member-access exclusion).
pub(crate) fn check_trace(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    callee: &Expr,
) {
    if let ExprKind::Ident(name) = &callee.kind
        && name == "trace"
    {
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoTrace,
            callee.span,
            callee.span.offset,
            "Must not call trace() function".to_string(),
        );
    }
}

/// `no-void-operator`: a `void` unary expression (the `void`
/// return *type* is a type expression, never this node, so it
/// stays allowed as in Royale).
pub(crate) fn check_void(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    expr: &Expr,
) {
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::NoVoidOperator,
        expr.span,
        expr.span.offset,
        "Must not use 'void' operator".to_string(),
    );
}

/// `no-wildcard-import`: an import whose path ends in `.*`.
pub(crate) fn check_wildcard_import(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    import: &Import,
) {
    if import.path.ends_with(".*") {
        // Import.span starts at the path; Royale reports at the
        // import node, whose first token is the  keyword —
        // recovered as the nearest import token before the path.
        let span = toks
            .iter()
            .rev()
            .find(|tok| {
                tok.span.offset < import.span.offset && matches!(tok.kind, TokenKind::KwImport)
            })
            .map_or(import.span, |tok| tok.span);
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoWildcardImport,
            span,
            span.offset,
            "Must not use wildcard import".to_string(),
        );
    }
}

/// `switch-default`: no `default` case. Position is the
/// `switch` keyword token (the statement carries no span),
/// recovered nearest-before-scrutinee as in `no-if-boolean`.
pub(crate) fn check_switch_default(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    scrutinee: &Expr,
    cases: &[Case],
) {
    if cases.iter().all(|case| case.value.is_some()) {
        let span = toks
            .iter()
            .rev()
            .find(|tok| {
                tok.span.offset < scrutinee.span.offset && matches!(tok.kind, TokenKind::KwSwitch)
            })
            .map_or(scrutinee.span, |tok| tok.span);
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::SwitchDefault,
            span,
            span.offset,
            "Missing 'default' clause in 'switch' statement".to_string(),
        );
    }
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
        if !matches!(key, ObjectKey::Num(_)) {
            let name = key.name();
            let count = counts.entry(name).or_insert(0);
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
