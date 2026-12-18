//! Production ASC parser: the `asc-frontend` grammar rebuilt with
//! [chumsky](https://crates.io/crates/chumsky) combinators over the
//! hand-rolled lexer's token stream (Kaneo #38).
//!
//! This is now the default behind `parser::parse`/`parse_all` and the
//! compiler-driver entry points in `parser::define_parse`. It produces
//! the same [`Expr`]/[`Stmt`] AST nodes as the hand parser and mirrors
//! `parse_all` recovery (lex errors collected, parser diagnostics
//! converted from token indices to lexer spans, merged by position).
//! The handwritten recursive-descent parser remains reachable through
//! `parser::parse_handwritten`/`parse_all_handwritten` and the
//! `ASC_PARSER=handwritten` runtime switch as a comparison oracle.
//! See `docs/workflow/chumsky-migration.md` for the assessment.
//!
//! Entry points mirror the production recovery mode
//! (`parse_all`): lexical errors are collected with
//! `tokenize_all`, parser diagnostics are converted from token
//! indices to lexer spans, the two lists are merged and sorted by
//! `(line, column)`, and the recovered output is returned alongside
//! the diagnostics (chumsky's `ParseResult` shape) instead of being
//! discarded.

#![allow(
    clippy::needless_pass_by_value,
    reason = "spike builders take owned Rc-backed parser handles and clone them into combinators"
)]
pub(crate) mod attrs;
pub(crate) mod composite_spike;
pub(crate) mod config_stmt;
pub(crate) mod control;
pub(crate) mod decl;
pub(crate) mod decl_spike;
pub(crate) mod error;
pub(crate) mod expr;
pub(crate) mod postfix;
pub(crate) mod primary;
pub(crate) mod program;
pub(crate) mod recover_spike;
pub(crate) mod simple;
pub(crate) mod snippet;
pub(crate) mod stmt;
pub(crate) mod tokens;
pub(crate) mod tokens_stmt;
pub(crate) mod types;
pub(crate) mod unary;

pub use error::SpikeError;

pub(crate) mod dispatch;
pub(crate) mod driver;

pub(crate) use dispatch::{
    dispatch_parse, dispatch_parse_all, dispatch_parse_all_script_body_with_defines,
    dispatch_parse_all_with_defines, dispatch_parse_script_body_with_defines,
    dispatch_parse_with_defines,
};
pub use driver::{on_worker, parse_expr, parse_program, parse_unit};
