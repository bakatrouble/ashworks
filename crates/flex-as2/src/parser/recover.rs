//! Statement-list parsing with recovery.
//!
//! New glue for this repository (FLEX-324), following
//! `asc-parser`'s chumsky conventions: lists are separator-led
//! repetitions with a close-brace guard inside blocks, and a
//! failed statement is skipped to the next `;`/newline boundary
//! via `recover_with(via_parser(…))`, yielding an
//! `ast::StatementKind::Error` placeholder (asc-parser's
//! `StmtKind::Error` convention). The list *contents* (which
//! statements, which spans) are upstream Rascal's
//! (`statement_list` in `parser/statement.rs`).

use super::BP;
use crate::ast::{Statement, StatementKind};
use crate::span::Span;
use crate::tokens::{Token, TokenKind};
use chumsky::prelude::*;
use chumsky::recovery::via_parser;

/// Recovery parser: skip tokens to just after the next
/// `;`/newline (or to a `}` that follows skipped junk, which is
/// left for the enclosing block), then yield an `Error`
/// statement spanning the skipped junk. At EOF with nothing
/// skipped it fails, so repetitions terminate.
pub(crate) fn recovery_stmt<'a>() -> BP<'a, Statement<'a>> {
    custom::<_, &[Token<'a>], Statement<'a>, crate::parser::Extra<'_>>(|inp| {
        let mut first_span: Option<Span> = None;
        while let Some(tok) = inp.peek_ref().copied() {
            match tok.kind {
                TokenKind::Semicolon | TokenKind::Newline => {
                    if first_span.is_none() {
                        first_span = Some(tok.span);
                    }
                    let _ = inp.next_ref();
                    break;
                }
                TokenKind::CloseBrace => {
                    if first_span.is_some() {
                        break;
                    }
                    // Stray `}` at document level (block lists
                    // guard against reaching here): consume it so
                    // the list makes progress.
                    first_span = Some(tok.span);
                    let _ = inp.next_ref();
                    break;
                }
                _ => {
                    if first_span.is_none() {
                        first_span = Some(tok.span);
                    }
                    let _ = inp.next_ref();
                }
            }
        }
        if let Some(span) = first_span {
            Ok(Statement::new(span, StatementKind::Error))
        } else {
            let cursor = inp.cursor();
            Err(Rich::custom(
                inp.span_since(&cursor),
                "unexpected end of input",
            ))
        }
    })
    .boxed()
}

/// Guard for block lists: fails without consuming when the next
/// token is `}` (upstream `statement_list(true)` breaks its loop
/// on `CloseBrace` before parsing another statement).
fn not_close_brace<'a>() -> BP<'a, ()> {
    custom::<_, &[Token<'a>], (), crate::parser::Extra<'_>>(|inp| {
        if matches!(inp.peek_ref().map(|t| t.kind), Some(TokenKind::CloseBrace)) {
            let cursor = inp.cursor();
            Err(Rich::custom(inp.span_since(&cursor), "unexpected }"))
        } else {
            Ok(())
        }
    })
    .boxed()
}

/// `statement_list` (upstream): separators (newlines/semicolons)
/// are consumed freely; inside a block the list ends at `}`.
/// Failed statements recover to the next separator.
pub(crate) fn stmt_list<'a>(
    stmt: BP<'a, Statement<'a>>,
    is_block: bool,
) -> BP<'a, Vec<Statement<'a>>> {
    let recovered = stmt.recover_with(via_parser(recovery_stmt()));
    let guard = if is_block {
        not_close_brace()
    } else {
        empty::<_, crate::parser::Extra<'_>>().boxed()
    };
    let item = super::seps()
        .ignore_then(guard.ignore_then(recovered))
        .boxed();
    item.repeated()
        .collect::<Vec<_>>()
        .then_ignore(super::seps())
        .boxed()
}
