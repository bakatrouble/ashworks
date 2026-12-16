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

use crate::ast::{Expr, Program, Stmt};
use crate::diag::AscCode;
use crate::lexer::{tokenize_all, Token, TokenKind};
use crate::parser::ParseError;
use chumsky::cache::{Cache, Cached};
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

/// Cached grammars: built once per worker thread, then reused for every
/// input by swapping the per-file token context in `SpikeState`.
#[derive(Clone)]
struct Grammars<'a> {
    expr: tokens::BP<'a, Expr>,
    unit: tokens::BP<'a, Program>,
    program: tokens::BP<'a, Vec<Stmt>>,
}

#[derive(Default)]
struct GrammarMaker;

impl Cached for GrammarMaker {
    type Parser<'src> = Grammars<'src>;

    #[allow(
        clippy::expect_used,
        reason = "cached grammar construction cannot fail; empty context is never parsed against"
    )]
    fn make_parser<'src>(self) -> Self::Parser<'src> {
        let dummy: Ctx = Arc::from(Vec::<Token>::new());
        let expr_b = expr::expr_parser(&dummy);
        let stmt_b = stmt::stmt_parser(&dummy, expr_b.clone());
        let unit = program::unit_parser(&dummy, stmt_b.clone());
        let program_stmts = stmt::stmt_list(&dummy, stmt_b, &[TokenKind::RBrace]);
        let program = program_stmts
            .then(program::trailing_rbraces())
            .map(|(stmts, _trailing)| stmts)
            .boxed();
        Grammars {
            expr: expr_b,
            unit,
            program,
        }
    }
}

thread_local! {
    static GRAMMARS: Cache<GrammarMaker> = Cache::default();
}

#[allow(
    clippy::expect_used,
    reason = "spike parse thread: spawn/join failure is a hard internal error, never a parse result"
)]
fn run<'a, O: Clone + Send>(
    parser: tokens::BP<'a, O>,
    ctx: &'a Ctx,
) -> (Option<O>, Vec<ParseError>) {
    let feeding: &[Token] = if matches!(ctx.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
        &ctx[..ctx.len() - 1]
    } else {
        &ctx[..]
    };
    let mut state = tokens::SpikeState {
        ctx: Some(ctx.clone()),
        ..tokens::SpikeState::default()
    };
    let result = parser.parse_with_state(feeding, &mut state);
    let pending_front = state.pending.last().cloned();
    let (output, raw_errors) = result.into_output_errors();
    let mut errors: Vec<ParseError> = raw_errors
        .into_iter()
        .map(|e| e.to_parse_error(ctx))
        .collect();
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
                code: AscCode::Uncoded,
            });
        }
    }
    // Leftover split tokens (e.g. an unmatched `>` from `>>`) are
    // trailing input production would reject.
    if let Some(front) = &pending_front {
        errors.push(ParseError {
            offset: front.span.offset,
            line: front.span.line,
            column: front.span.column,
            message: tokens::expecting_message("end of program", &front.kind),
            code: AscCode::Uncoded,
        });
    }
    errors.sort_by_key(|e| (e.line, e.column));
    (output, errors)
}

type WorkerJob = Box<dyn FnOnce() + Send>;

struct Worker {
    jobs: std::sync::mpsc::Sender<WorkerJob>,
}

thread_local! {
    static WORKER: std::cell::RefCell<Option<Worker>> =
        const { std::cell::RefCell::new(None) };
}

/// Run a parse on one reused 16 MiB-stack worker thread per caller
/// thread. Boxed parsers wrap `Rc` and are built inside the job.
#[allow(
    clippy::expect_used,
    reason = "spike parse worker: spawn/channel failure is a hard internal error"
)]
fn on_worker<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    use std::sync::mpsc;
    WORKER.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            let (jobs_tx, jobs_rx): (mpsc::Sender<WorkerJob>, mpsc::Receiver<WorkerJob>) =
                mpsc::channel();
            std::thread::Builder::new()
                .name("chumsky-spike".to_string())
                .stack_size(16 * 1024 * 1024)
                .spawn(move || {
                    while let Ok(job) = jobs_rx.recv() {
                        job();
                    }
                })
                .expect("spike parser thread spawns");
            *slot = Some(Worker { jobs: jobs_tx });
        }
        let worker = slot.as_ref().expect("spike worker");
        let jobs = worker.jobs.clone();
        let (results_tx, results_rx) = mpsc::sync_channel(1);
        jobs.send(Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            let _ = results_tx.send(result);
        }))
        .expect("spike worker alive");
        match results_rx.recv().expect("spike worker alive") {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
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
            code: e.code,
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
    let mut parser_errors = parser_errors;
    parser_errors.sort_by_key(|e| (e.line, e.column));
    let mut seen_error = false;
    parser_errors.retain(|error| {
        let trailing_brace =
            error.message == "Syntax error: extra characters found after end of program.";
        let keep = !trailing_brace || !seen_error;
        seen_error |= keep;
        keep
    });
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
fn parse_expr_inner(ctx: Ctx, lex: Vec<ParseError>) -> (Option<Expr>, Vec<ParseError>) {
    let parser = GRAMMARS.with(|grammars| grammars.get().expr.clone());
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

fn parse_unit_inner(
    ctx: Ctx,
    lex: Vec<ParseError>,
) -> (Option<crate::ast::Program>, Vec<ParseError>) {
    let parser = GRAMMARS.with(|grammars| grammars.get().unit.clone());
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

fn parse_program_inner(ctx: Ctx, lex: Vec<ParseError>) -> (Option<Vec<Stmt>>, Vec<ParseError>) {
    let parser = GRAMMARS.with(|grammars| grammars.get().program.clone());
    let (output, mut errors) = run(parser, &ctx);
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

/// Parse one expression from `src` with the spike grammar.
/// Returns the recovered expression (when the parser produced one)
/// and every diagnostic, lexical first by position.
#[must_use]
pub fn parse_expr(src: &str) -> (Option<Expr>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    on_worker(move || parse_expr_inner(ctx, lex))
}

/// Parse a whole compilation unit with the spike grammar.
#[must_use]
pub fn parse_unit(src: &str) -> (Option<crate::ast::Program>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    on_worker(move || parse_unit_inner(ctx, lex))
}

/// Parse a script-level statement sequence with the spike grammar.
#[must_use]
pub fn parse_program(src: &str) -> (Option<Vec<Stmt>>, Vec<ParseError>) {
    let (ctx, lex) = setup(src);
    on_worker(move || parse_program_inner(ctx, lex))
}

/// Runtime escape hatch: this parser is the default, so dispatch is skipped
/// only when `ASC_PARSER=handwritten` is set (debug/oracle use). Read once
/// per process; unset or any other value means Chumsky is used.
fn use_chumsky() -> bool {
    static FORCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FORCE.get_or_init(|| std::env::var("ASC_PARSER").as_deref() != Ok("handwritten"))
}

/// Defensive diagnostic for a Chumsky parse that produced neither
/// output nor errors (should not happen; loud rather than silent).
fn no_output_error() -> ParseError {
    ParseError {
        offset: 0,
        line: 1,
        column: 1,
        message: "Syntax error: expecting identifier before end of program.".to_string(),
        code: AscCode::Uncoded,
    }
}

/// `parser::parse` dispatch target: the first (position-sorted) diagnostic
/// stands in for the hand parser's fail-fast error. `None` means the
/// `ASC_PARSER=handwritten` escape hatch was selected.
pub(crate) fn dispatch_parse(src: &str) -> Option<Result<Program, ParseError>> {
    if !use_chumsky() {
        return None;
    }
    // The handwritten fail-fast entry point tokenizes without recovery. In
    // particular, a failed XML scan must not turn its remaining text into
    // unrelated tokens before the lexical error is returned.
    let tokens = match crate::lexer::tokenize(src) {
        Ok(tokens) => tokens,
        Err(error) => {
            return Some(Err(ParseError {
                offset: error.offset,
                line: error.line,
                column: error.column,
                message: error.message,
                code: error.code,
            }));
        }
    };
    let ctx: Ctx = Arc::from(tokens.into_boxed_slice());
    let (prog, errors) = on_worker(move || parse_unit_inner(ctx, Vec::new()));
    Some(if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(no_output_error()),
        }
    } else {
        Err(errors.into_iter().next().unwrap_or_else(no_output_error))
    })
}

/// `parser::parse_all` dispatch target. `None` means the
/// `ASC_PARSER=handwritten` escape hatch was selected.
pub(crate) fn dispatch_parse_all(src: &str) -> Option<Result<Program, Vec<ParseError>>> {
    if !use_chumsky() {
        return None;
    }
    let (prog, errors) = parse_unit(src);
    Some(if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(vec![no_output_error()]),
        }
    } else {
        Err(errors)
    })
}

#[cfg(test)]
mod tests {
    use super::on_worker;

    #[test]
    fn worker_propagates_panics_and_remains_usable() {
        let result = std::panic::catch_unwind(|| on_worker(|| panic!("worker test panic")));
        assert!(result.is_err());
        assert_eq!(on_worker(|| 42), 42);
    }
}
