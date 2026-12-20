//! AS2 parser: chumsky grammar over the logos token stream.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser.rs` and
//! `crates/rascal/src/internal/as2/parser/{expression,statement,class,document}.rs`,
//! commit `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: the winnow grammar is
//! translated to chumsky combinators over `&[Token]` following
//! `asc-parser` conventions (boxed recursive handles, token-kind
//! matchers that skip newlines exactly where upstream's
//! `ignore_newlines` wrapper did, statement-level recovery via
//! `recover_with(via_parser(…))`, errors converted to this crate's
//! structured `Diagnostic`). The grammar productions, span
//! constructions and the precedence-rotation algorithm
//! (`operator.rs`) are upstream's, so ASTs match the Rascal oracle
//! fixtures exactly; see `tests/fixtures/README.md`.
//! Extensions over upstream (design §7): `do…while`, `intrinsic`,
//! and `on(…)`/`onClipEvent(…)` timeline handlers.

#![expect(
    clippy::needless_pass_by_value,
    reason = "grammar builders take owned boxed parser handles and clone them into combinators (asc-parser convention)"
)]

pub(crate) mod class;
pub(crate) mod control;
pub(crate) mod decl;
pub(crate) mod expr;
pub(crate) mod operator;
pub(crate) mod recover;
pub(crate) mod simple;
pub(crate) mod steps;
pub(crate) mod stmt;

use crate::ast::Document;
use crate::diag::{Diagnostic, Severity};
use crate::lexer::Lexer;
use crate::span::{FileId, Span};
use crate::tokens::{Token, TokenKind};
use chumsky::Boxed;
use chumsky::cache::{Cache, Cached};
use chumsky::extra;
use chumsky::prelude::*;

/// Grammar cache maker (asc-parser `GrammarMaker` shape): the
/// boxed grammar is built once per thread and reused across
/// parses; building it per document dominated parse cost on
/// small files (measured in design §12.3).
#[derive(Default)]
struct GrammarMaker;

impl Cached for GrammarMaker {
    type Parser<'src> = BP<'src, Document>;

    fn make_parser<'src>(self) -> Self::Parser<'src> {
        stmt::document_parser()
    }
}

thread_local! {
    static GRAMMAR: Cache<GrammarMaker> = Cache::default();
}

/// Parser extra: `Rich` errors over tokens (alpha.8's
/// `extra::Default` carries the *empty* error type, so rich errors
/// must be selected explicitly via `extra::Err<Rich<…>>` — the
/// asc-parser `SpikeExtra` shape with the stock error).
pub(crate) type Extra<'a> = extra::Err<Rich<'a, Token<'a>>>;

/// Boxed parser over a token slice with rich errors (asc-parser's
/// `BP` shape). Our matchers emit `Rich::custom` messages and the
/// driver converts spans back to token spans.
pub(crate) type BP<'a, O> = Boxed<'a, 'a, &'a [Token<'a>], O, Extra<'a>>;

/// Parse-error code stamped on parser diagnostics.
pub(crate) const PARSE_CODE: &str = "flex-as2.parse";

/// Parse a whole document (mirrors upstream `parse_document`):
/// lexes (BOM stripped; spans/raws relative to the stripped text)
/// and parses a statement list. On any error — lexical unknown
/// tokens are *not* errors here, matching upstream, whose lexer
/// never fails — returns every diagnostic collected through
/// statement-level recovery; `Ok` only when none were recorded
/// (asc-parser `parse_all` convention).
pub fn parse_document<'a>(
    source: &'a str,
    file_id: FileId,
    file_name: Option<String>,
) -> Result<Document, Vec<Diagnostic>> {
    let tokens = Lexer::new(source, file_id).into_vec();
    // The grammar's input lifetime is the token slice's; the AST
    // itself borrows only `source`. Leak the (small) token vector
    // so the convenience entry point can return a source-lifetime
    // AST — bounded by files per compile. Callers that parse many
    // documents (LSP) should use `parse_tokens` with owned tokens.
    let leaked: &'a [Token<'a>] = Box::leak(tokens.into_boxed_slice());
    parse_tokens(source, leaked, file_id, file_name)
}

/// Parse a pre-lexed token stream (upstream `parse_document(&[Token])`
/// shape): the caller owns `tokens` and must keep the slice alive
/// while the returned AST is in use (the AST borrows `source`
/// text, not the tokens, but the grammar's input lifetime ties
/// the two for the call).
pub fn parse_tokens<'a>(
    source: &'a str,
    tokens: &'a [Token<'a>],
    file_id: FileId,
    file_name: Option<String>,
) -> Result<Document, Vec<Diagnostic>> {
    let stripped = crate::lexer::strip_bom(source);
    let grammar = GRAMMAR.with(|g| g.get().clone());
    let result = grammar.parse(tokens);
    let errors: Vec<Diagnostic> = result
        .errors()
        .map(|err| rich_to_diagnostic(err, tokens, stripped, file_name.as_deref(), file_id))
        .collect();
    if errors.is_empty() {
        let mut document = result
            .into_output()
            .unwrap_or_else(|| Document { statements: vec![] });
        crate::ast::number_nodes(&mut document);
        Ok(document)
    } else {
        Err(errors)
    }
}

fn rich_to_diagnostic(
    err: &Rich<'_, Token<'_>>,
    tokens: &[Token<'_>],
    source: &str,
    file_name: Option<&str>,
    file_id: FileId,
) -> Diagnostic {
    let range = err.span();
    let span = token_span(tokens, range.start, file_id);
    let message = match err.reason() {
        chumsky::error::RichReason::Custom(msg) => msg.clone(),
        chumsky::error::RichReason::ExpectedFound { expected, .. } => {
            if expected.is_empty() {
                "unexpected token".to_string()
            } else {
                let pats: Vec<String> = expected.iter().map(|p| format!("{p}")).collect();
                format!("expected {}", pats.join(" or "))
            }
        }
    };
    Diagnostic::at(
        file_name.map(ToString::to_string),
        source,
        span,
        Severity::Error,
        message,
        Some(PARSE_CODE),
    )
}

/// Statement separators inside lists/bodies: semicolons and
/// newlines (upstream loops consume both between items).
pub(crate) fn seps<'a>() -> BP<'a, ()> {
    any::<'_, _, crate::parser::Extra<'_>>()
        .try_map(|t: Token<'a>, span| {
            if matches!(t.kind, TokenKind::Semicolon | TokenKind::Newline) {
                Ok(())
            } else {
                Err(Rich::custom(span, "expected separator"))
            }
        })
        .repeated()
        .collect::<Vec<_>>()
        .ignore_then(empty::<_, crate::parser::Extra<'_>>())
        .boxed()
}

/// Token span for a token-index range (clamped; empty input yields
/// a zero span at the file).
#[must_use]
pub fn token_span(tokens: &[Token<'_>], index: usize, file_id: FileId) -> Span {
    tokens
        .get(index)
        .map_or_else(|| Span::new_unchecked(0, 0, file_id), |t| t.span)
}

/// Skip newlines (upstream `skip_newlines`): every token matcher in
/// this grammar skips leading `Newline` tokens, exactly where
/// upstream wrapped matchers in `ignore_newlines`.
pub(crate) fn skip_nl<'a>() -> BP<'a, ()> {
    kind_is(TokenKind::Newline)
        .repeated()
        .collect::<Vec<_>>()
        .ignore_then(empty::<_, crate::parser::Extra<'_>>())
        .boxed()
}

/// Match one token kind, without skipping newlines.
pub(crate) fn kind_is<'a>(want: TokenKind) -> BP<'a, Token<'a>> {
    any::<'_, _, crate::parser::Extra<'_>>()
        .try_map(move |t: Token<'a>, span| {
            if t.kind == want {
                Ok(t)
            } else {
                Err(Rich::custom(
                    span,
                    format!("expected {}, found {}", want.describe(), t.kind.describe()),
                ))
            }
        })
        .boxed()
}

/// Match one token kind after skipping newlines (the grammar's
/// basic terminal; upstream `TokenKind`'s `Parser` impl).
pub(crate) fn tok<'a>(want: TokenKind) -> BP<'a, Token<'a>> {
    skip_nl().ignore_then(kind_is(want)).boxed()
}

/// Comma separator for lists (boxed `()` parser).
pub(crate) fn comma_sep<'a>() -> BP<'a, ()> {
    tok(TokenKind::Comma)
        .ignore_then(empty::<_, Extra<'_>>())
        .boxed()
}

/// Match a keyword token after skipping newlines.
pub(crate) fn kw<'a>(want: crate::tokens::Keyword) -> BP<'a, Token<'a>> {
    tok(TokenKind::Keyword(want))
}

/// Match an identifier token after skipping newlines.
pub(crate) fn ident_tok<'a>() -> BP<'a, Token<'a>> {
    tok(TokenKind::Identifier)
}

/// Match an identifier with exact text (contextual keywords:
/// `do`, `on`, `onClipEvent`, `intrinsic` — none are lexer
/// keywords, upstream or here).
pub(crate) fn ident_is<'a>(text: &'static str) -> BP<'a, Token<'a>> {
    skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(move |t: Token<'a>, span| {
                if t.kind == TokenKind::Identifier && t.raw == text {
                    Ok(t)
                } else {
                    Err(Rich::custom(span, format!("expected {text}")))
                }
            }),
        )
        .boxed()
}

/// Match any operator token (`TokenKind::Operator(_)`), newlines
/// skipped. Returns the token; mapping to `BinaryOperator` happens
/// in the expression fold.
pub(crate) fn any_operator<'a>() -> BP<'a, Token<'a>> {
    skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(|t: Token<'a>, span| {
                if matches!(t.kind, TokenKind::Operator(_)) {
                    Ok(t)
                } else {
                    Err(Rich::custom(span, "expected operator"))
                }
            }),
        )
        .boxed()
}
