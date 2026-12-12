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
pub(crate) mod attrs;
pub(crate) mod control;
pub(crate) mod decl;
pub(crate) mod error;
pub(crate) mod expr;
pub(crate) mod postfix;
pub(crate) mod primary;
pub(crate) mod program;
pub(crate) mod simple;
pub(crate) mod stmt;
pub(crate) mod tokens;
pub(crate) mod types;
pub(crate) mod unary;

pub use error::SpikeError;

use crate::ast::{Expr, Stmt};
use crate::lexer::{tokenize_all, Token, TokenKind};
use crate::parser::ParseError;
use chumsky::Parser as _;
use std::sync::Arc;
use tokens::Ctx;

/// Shared driver: tokenize with recovery, build the context, and
/// merge lexical + parser diagnostics exactly like
/// `parser::parse_all` (lex first, stable sort by position).
/// First token where bracket nesting exceeds `MAX_PARSE_DEPTH`
/// (string/regex/XML tokens are single lexemes and never count).
fn first_deep_token(ctx: &Ctx) -> Option<Token> {
    let limit = i32::try_from(crate::parser::recover::MAX_PARSE_DEPTH).unwrap_or(i32::MAX);
    let mut depth: i32 = 0;
    for tok in ctx.iter() {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBrace | TokenKind::LBracket => {
                depth += 1;
                if depth > limit {
                    return Some(tok.clone());
                }
            }
            TokenKind::RParen | TokenKind::RBrace | TokenKind::RBracket => {
                depth = (depth - 1).max(0);
            }
            _ => {}
        }
    }
    None
}

fn run<'a, O: Clone>(parser: tokens::BP<'a, O>, ctx: &'a Ctx) -> (Option<O>, Vec<ParseError>) {
    let feeding: &[Token] = if matches!(ctx.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
        &ctx[..ctx.len() - 1]
    } else {
        &ctx[..]
    };
    let mut state = chumsky::inspector::RollbackState(tokens::SpikeState::default());
    let result = parser.parse_with_state(feeding, &mut state);
    let output = result.output().cloned();
    let mut errors: Vec<ParseError> = result.errors().map(|e| e.to_parse_error(ctx)).collect();
    // Surface the depth diagnostic when bracket nesting tripped
    // the guard: guard failures inside choice alternatives are
    // merged/rewound away during cascading insert-recovery, so
    // re-derive the trip point from the token stream (only when
    // the parse already failed, so valid inputs are untouched).
    if !errors.is_empty() {
        if let Some(tok) = first_deep_token(ctx) {
            errors.push(ParseError {
                offset: tok.span.offset,
                line: tok.span.line,
                column: tok.span.column,
                message: "Syntax error: input nested too deeply.".to_string(),
            });
        }
    }
    // Leftover split tokens (e.g. an unmatched `>` from `>>`) are
    // trailing input production would reject.
    if let Some(front) = state.0.pending.last() {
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
    // Mirror production `parse_all`'s interleaved scanner/parser
    // quirk: an attribute diagnostic is swallowed when a
    // line-terminator string error follows it on the same line.
    let parser_errors: Vec<ParseError> = parser_errors
        .into_iter()
        .filter(|pe| {
            !(pe.message.starts_with(
                "Syntax error: expected a definition keyword (such as function) after attribute",
            ) && lex.iter().any(|le| {
                le.line == pe.line
                    && le.column > pe.column
                    && le
                        .message
                        .contains("must be terminated before the line break")
            }))
        })
        .collect();
    lex.extend(parser_errors);
    lex.sort_by_key(|e| (e.line, e.column));
    lex
}

/// Post-parse AST depth check (production `check_ast_depth`,
/// iterative): on excess depth the program is discarded and the
/// clean `input nested too deeply` diagnostic is returned.
fn depth_check(prog: crate::ast::Program) -> (Option<crate::ast::Program>, Option<ParseError>) {
    match crate::parser::depth::check_ast_depth(&prog) {
        Ok(()) => (Some(prog), None),
        Err(error) => (None, Some(error)),
    }
}

/// Parse one expression from `src` with the spike grammar.
/// Returns the recovered expression (when the parser produced one)
/// and every diagnostic, lexical first by position.
#[must_use]
pub fn parse_expr(src: &str) -> (Option<Expr>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    let parser = expr::expr_parser(&ctx);
    let (output, mut errors) = run(parser, &ctx);
    let output = match output {
        Some(expr) => {
            let prog = crate::ast::Program {
                packages: Vec::new(),
                statements: vec![Stmt::Expr(expr)],
                span: tokens::tok_at(&ctx, 0).span,
            };
            let (checked, depth_error) = depth_check(prog);
            if let Some(error) = depth_error {
                errors.push(error);
            }
            checked.and_then(|prog| {
                prog.statements
                    .into_iter()
                    .next()
                    .and_then(|stmt| match stmt {
                        Stmt::Expr(expr) => Some(expr),
                        _ => None,
                    })
            })
        }
        None => None,
    };
    (output, merge(lex, errors))
}

/// Parse a whole compilation unit (packages + script statements)
/// with the spike grammar, producing the production [`Program`].
#[must_use]
pub fn parse_unit(src: &str) -> (Option<crate::ast::Program>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    let expr_b = expr::expr_parser(&ctx);
    let stmt_b = stmt::stmt_parser(&ctx, expr_b);
    let parser = program::unit_parser(&ctx, stmt_b);
    let (output, mut errors) = run(parser, &ctx);
    let output = match output {
        Some(prog) => {
            let (checked, depth_error) = depth_check(prog);
            if let Some(error) = depth_error {
                errors.push(error);
            }
            checked
        }
        None => None,
    };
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
    let parser = stmts
        .then(program::trailing_rbraces())
        .map(|(stmts, _trailing)| stmts);
    let (output, mut errors) = run(parser.boxed(), &ctx);
    let output = match output {
        Some(stmts) => {
            let prog = crate::ast::Program {
                packages: Vec::new(),
                statements: stmts,
                span: tokens::tok_at(&ctx, 0).span,
            };
            let (checked, depth_error) = depth_check(prog);
            if let Some(error) = depth_error {
                errors.push(error);
            }
            checked.map(|prog| prog.statements)
        }
        None => None,
    };
    (output, merge(lex, errors))
}
