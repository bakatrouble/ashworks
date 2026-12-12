//! Feasibility spike: the `asc-frontend` expression/statement
//! grammar rebuilt with [chumsky](https://crates.io/crates/chumsky)
//! 0.14 combinators over the hand-rolled lexer's token stream.
//!
//! Round 1 scope (Kaneo #38): production stays the hand-written
//! recursive-descent parser in `parser::parse`/`parse_all`; this
//! module is feature-gated (`chumsky-spike`), produces the same
//! [`Expr`]/[`Stmt`] AST nodes, and exists only to measure how much
//! of the hand parser's error-recovery and diagnostic behaviour a
//! combinator grammar reproduces. See
//! `docs/workflow/chumsky-migration.md` for the assessment.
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
pub(crate) mod control;
pub(crate) mod decl;
pub(crate) mod error;
pub(crate) mod expr;
pub(crate) mod postfix;
pub(crate) mod primary;
pub(crate) mod simple;
pub(crate) mod stmt;
pub(crate) mod tokens;
pub(crate) mod types;
pub(crate) mod unary;

pub use error::SpikeError;

use crate::ast::{Expr, Stmt};
use crate::lexer::{tokenize_all, Token, TokenKind};
use crate::parser::ParseError;
use chumsky::IterParser as _;
use chumsky::Parser as _;
use std::sync::Arc;
use tokens::Ctx;

/// Shared driver: tokenize with recovery, build the context, and
/// merge lexical + parser diagnostics exactly like
/// `parser::parse_all` (lex first, stable sort by position).
fn run<'a, O: Clone>(parser: tokens::BP<'a, O>, ctx: &'a Ctx) -> (Option<O>, Vec<ParseError>) {
    let feeding: &[Token] = if ctx.len() > 1 {
        &ctx[..ctx.len() - 1]
    } else {
        &ctx[..]
    };
    let mut state = chumsky::inspector::RollbackState(Vec::new());
    let result = parser.parse_with_state(feeding, &mut state);
    let output = result.output().cloned();
    let mut errors: Vec<ParseError> = result.errors().map(|e| e.to_parse_error(ctx)).collect();
    // Leftover split tokens (e.g. an unmatched `>` from `>>`) are
    // trailing input production would reject.
    if let Some(front) = state.0.last() {
        errors.push(ParseError {
            offset: front.span.offset,
            line: front.span.line,
            column: front.span.column,
            message: tokens::expecting_message("end of program", &front.kind),
        });
    }
    errors.sort_by_key(|e| (e.line, e.column));
    (output, errors)
}

fn setup(src: &str) -> (Ctx, Vec<ParseError>) {
    let (toks, lex_errors) = tokenize_all(src);
    let ctx: Ctx = Arc::from(toks.into_boxed_slice());
    let errors: Vec<ParseError> = lex_errors
        .into_iter()
        .map(|e| ParseError {
            offset: e.offset,
            line: e.line,
            column: e.column,
            message: e.message,
        })
        .collect();
    (ctx, errors)
}

fn merge(mut lex: Vec<ParseError>, parser_errors: Vec<ParseError>) -> Vec<ParseError> {
    lex.extend(parser_errors);
    lex.sort_by_key(|e| (e.line, e.column));
    lex
}

/// Parse one expression from `src` with the spike grammar.
/// Returns the recovered expression (when the parser produced one)
/// and every diagnostic, lexical first by position.
#[must_use]
pub fn parse_expr(src: &str) -> (Option<Expr>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    let parser = expr::expr_parser(&ctx);
    let (output, errors) = run(parser, &ctx);
    (output, merge(lex, errors))
}

/// Parse a statement sequence (script level) with the spike
/// grammar. Returns the recovered statements and every diagnostic.
#[must_use]
pub fn parse_program(src: &str) -> (Option<Vec<Stmt>>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    let expr_b = expr::expr_parser(&ctx);
    let stmt_b = stmt::stmt_parser(&ctx, expr_b);
    let stmts = stmt::stmt_list(&ctx, stmt_b, &[TokenKind::RBrace]);
    // Stray `}` at top level: production reports
    // `extra characters found after end of program.` at the first
    // one (only when no earlier error was recorded — the spike
    // cannot observe the global error count in a combinator, so it
    // always reports; that costs at most one extra trailing
    // diagnostic after an earlier error).
    let trailing = tokens::kind_is(&TokenKind::RBrace)
        .repeated()
        .collect::<Vec<_>>()
        .validate(|toks: Vec<Token>, extra, emit| {
            if !toks.is_empty() {
                let mut span = extra.span();
                span.end = span.start;
                emit.emit(SpikeError::at(
                    span,
                    "Syntax error: extra characters found after end of program.".to_string(),
                ));
            }
            toks
        });
    let parser = stmts.then(trailing).map(|(stmts, _trailing)| stmts);
    let (output, errors) = run(parser.boxed(), &ctx);
    (output, merge(lex, errors))
}
