//! Function-body rules (FLEX-21 follow-up 2):
//! `missing-constructor-super` and `override-super`.
//! (`vars-on-top` lives in `lint_vars`.)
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

use crate::lint::{Diagnostic, LintOptions, RuleId};
use crate::lint_checks::push_diag;
use crate::lint_suppress::Suppressions;
use asc_frontend::ast::{ExprKind, FunctionDef, SelectorKind, Stmt};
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
    if !def.attrs.iter().any(|a| a == "override") {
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
    let Stmt::Expr(expr) = &body[0] else {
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
