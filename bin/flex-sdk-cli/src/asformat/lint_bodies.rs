//! Function-body rules (FLEX-21 follow-ups 2 and 4):
//! `missing-constructor-super`, `override-super`,
//! `no-constructor-return-type`, `max-params`, and
//! `max-block-depth`. (`vars-on-top` lives in `lint_vars`.)
//!
//! - `missing-constructor-super` mirrors
//!   `MissingConstructorSuperRule`'s recursive `super()`
//!   search; here it is a token scan of the constructor
//!   body span (`super` keyword token immediately followed
//!   by `(`), which accepts exactly the same call shapes —
//!   `super.foo()` (member call) does not count in either.
//! - `override-super` mirrors
//!   `OverrideContainsOnlySuperCallRule`: an `override`
//!   whose body is exactly one `super.<name>(…)` call statement.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId};
use crate::asformat::lint_checks::push_diag;
use crate::asformat::lint_suppress::Suppressions;
use asc_frontend::ast::{ExprKind, FunctionDef, SelectorKind, Stmt, StmtKind};
use asc_frontend::lexer::{Token, TokenKind};

/// `missing-constructor-super`: a constructor (direct class
/// member whose name is the class name) whose body contains
/// no `super(...)` call. Token scan: a `super` keyword token
/// immediately followed by `(` anywhere inside the body
/// span — the same shapes Royale's recursive search accepts
/// (nested-scope calls included; `super.foo()` excluded).
pub(crate) fn check_missing_constructor_super(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    def: &FunctionDef,
) {
    let Some(close) = def.close_span else {
        return;
    };
    let body_start = def.span.offset;
    let has_super = toks.windows(2).any(|pair| {
        matches!(pair[0].kind, TokenKind::KwSuper)
            && matches!(pair[1].kind, TokenKind::LParen)
            && pair[0].span.offset >= body_start
            && pair[0].span.offset < close.offset
    });
    if !has_super {
        let span = def.name_span.unwrap_or(def.span);
        let name = def.name.as_deref().unwrap_or_default();
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::MissingConstructorSuper,
            span,
            def.span.offset,
            format!("Constructor '{name}' does not include 'super()' call"),
        );
    }
}

/// `no-constructor-return-type`: a constructor (direct
/// class member named as the class, not an accessor)
/// declaring a return type. Position is the name token,
/// as in Royale's name-expression problem.
pub(crate) fn check_no_constructor_return_type(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
) {
    if def.is_getter || def.is_setter {
        return;
    }
    if let Some(ty) = &def.sig.return_type {
        let span = def.name_span.unwrap_or(def.span);
        let name = def.name.as_deref().unwrap_or_default();
        push_diag(
            opts,
            out,
            suppressions,
            RuleId::NoConstructorReturnType,
            span,
            def.span.offset,
            format!(
                "Constructor '{name}' must not specify '{}' return type",
                ty.qualified()
            ),
        );
    }
}

/// `override-super`: an `override` method whose body is
/// exactly one `super.<own-name>(…)` call statement.
pub(crate) fn check_override_super(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    def: &FunctionDef,
) {
    if !def
        .attrs
        .has_modifier(asc_frontend::ast::Modifiers::OVERRIDE)
    {
        return;
    }
    let Some(body) = &def.body else {
        return;
    };
    if body.len() != 1 {
        return;
    }
    let Some(name) = &def.name else {
        return;
    };
    let StmtKind::Expr(expr) = &body[0].kind else {
        return;
    };
    let ExprKind::Call { callee, .. } = &expr.kind else {
        return;
    };
    let ExprKind::Member { base, selector } = &callee.kind else {
        return;
    };
    if !matches!(base.kind, ExprKind::Super) {
        return;
    }
    let SelectorKind::Name(called) = &selector.kind else {
        return;
    };
    if called != name {
        return;
    }
    let span = def.name_span.unwrap_or(def.span);
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::OverrideSuper,
        span,
        def.span.offset,
        format!("Method override '{name}' must contain more than call to 'super.{name}'"),
    );
}

/// The parameter-list container span (Royale's problem
/// position for both max rules): the `(` token after the
/// function name, falling back to the first parameter.
fn params_container_span(toks: &[Token], def: &FunctionDef) -> asc_frontend::lexer::Span {
    toks.iter()
        .find(|tok| matches!(tok.kind, TokenKind::LParen) && tok.span.offset >= def.span.offset)
        .map_or_else(
            || def.sig.params.first().map_or(def.span, |param| param.span),
            |tok| tok.span,
        )
}

/// `max-params`: parameter nodes (a rest parameter counts
/// as one) strictly over the configured maximum, reported
/// once per definition at the parameter list.
pub(crate) fn check_max_params(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    def: &FunctionDef,
) {
    let Some(maximum) = opts.int_value(RuleId::MaxParams) else {
        return;
    };
    let count = def.sig.params.len();
    if u32::try_from(count).unwrap_or(u32::MAX) <= maximum {
        return;
    }
    let name = def.name.as_deref().unwrap_or_default();
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::MaxParams,
        params_container_span(toks, def),
        def.span.offset,
        format!(
            "Function '{name}' has {count} parameters, but expected no more than {maximum} parameters"
        ),
    );
}

/// `max-block-depth`: deepest last-child block nesting
/// strictly over the configured maximum, reported once per
/// definition (Royale computes one depth per function).
pub(crate) fn check_max_block_depth(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    def: &FunctionDef,
) {
    let Some(maximum) = opts.int_value(RuleId::MaxBlockDepth) else {
        return;
    };
    let Some(body) = &def.body else {
        return;
    };
    let depth = scoped_depth(body);
    if depth <= usize::try_from(maximum).unwrap_or(usize::MAX) {
        return;
    }
    let name = def.name.as_deref().unwrap_or_default();
    push_diag(
        opts,
        out,
        suppressions,
        RuleId::MaxBlockDepth,
        params_container_span(toks, def),
        def.span.offset,
        format!(
            "Function '{name}' has blocks nested {depth} levels deep, but expected no deeper than {maximum} levels"
        ),
    );
}

/// Mirror of `MaxBlockDepthRule.getMaxDepth` over a scoped
/// statement list: the maximum, over children, of the
/// last-child block resolution (see `last_child_block`).
fn scoped_depth(stmts: &[Stmt]) -> usize {
    stmts.iter().map(stmt_contrib).max().unwrap_or(0)
}

fn stmt_contrib(stmt: &Stmt) -> usize {
    match &stmt.kind {
        StmtKind::Block(stmts) => scoped_depth(stmts) + 1,
        StmtKind::Switch { cases, .. } => {
            // The switch body block itself counts one level;
            // each case contributes via its last statement's
            // block resolution (Royale iterates case nodes as
            // statements of that block).
            let inner = cases
                .iter()
                .filter_map(|case| case.body.last())
                .map(|last| match last_child_block(last) {
                    Some(block) => scoped_depth(block) + 1,
                    None => 0,
                })
                .max()
                .unwrap_or(0);
            inner + 1
        }
        _ => match last_child_block(stmt) {
            Some(block) => scoped_depth(block) + 1,
            None => 0,
        },
    }
}

/// Royale's possibleBlock resolution: the statement's last
/// child, unwrapping a conditional (`if`) exactly once,
/// kept only when it is a block. `try` without `finally`
/// resolves to its last catch clause — never a block.
fn last_child_block(stmt: &Stmt) -> Option<&Vec<Stmt>> {
    let candidate = last_child_stmt(stmt)?;
    match &candidate.kind {
        StmtKind::Block(stmts) => Some(stmts),
        StmtKind::If { .. } => match last_child_stmt(candidate) {
            Some(child) => match &child.kind {
                StmtKind::Block(stmts) => Some(stmts),
                _ => None,
            },
            None => None,
        },
        _ => None,
    }
}

fn last_child_stmt(stmt: &Stmt) -> Option<&Stmt> {
    match &stmt.kind {
        StmtKind::If {
            then_branch,
            else_branch,
            ..
        } => Some(else_branch.as_deref().unwrap_or(then_branch)),
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::ForIn { body, .. }
        | StmtKind::With { body, .. }
        | StmtKind::Labeled { body, .. } => Some(body),
        StmtKind::Try {
            finally: Some(finally),
            ..
        } => Some(finally),
        _ => None,
    }
}
