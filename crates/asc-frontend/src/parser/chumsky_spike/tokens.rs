//! Token-stream plumbing for the chumsky spike: kind matchers over the
//! hand-rolled lexer's tokens, insert-token recovery (`expect_insert`,
//! statement terminators), lookahead, and index-to-span mapping.
//!
//! The lexer is reused unchanged: the spike consumes its `Token`s
//! (including `newline_before` for ASI) and never sees source text.

use super::error::SpikeError;
use crate::lexer::{Span, Token, TokenKind};
use chumsky::inspector::RollbackState;
use chumsky::prelude::*;
use chumsky::{extra, Boxed, DefaultExpected};
use std::mem::Discriminant;
use std::sync::Arc;

/// Shared token stream (including the trailing `Eof` token) used for
/// span lookup inside parser closures.
pub(crate) type Ctx = Arc<[Token]>;

/// Mutable parser state: the pending-token stack (the hand
/// parser's `pending` injection buffer for splitting `>>`/`>=`
/// closes) plus the block-kind stack for `check_attr`.
/// `RollbackState` snapshots it at every combinator checkpoint,
/// so choice backtracking restores both stacks.
#[derive(Clone, Default)]
pub(crate) struct SpikeState {
    pub(crate) pending: Vec<Token>,
    pub(crate) blocks: Vec<crate::parser::program::BlockKind>,
    /// Live guarded-recursion depth (mirrors the hand parser's
    /// `Parser::depth` / `MAX_PARSE_DEPTH`).
    pub(crate) depth: u32,
}

/// Parser extra carrying [`SpikeState`].
pub(crate) type SpikeExtra = extra::Full<SpikeError, RollbackState<SpikeState>, ()>;

/// Wrap a recursive parser handle with the live-depth guard:
/// entry increments the shared depth (clean `input nested too
/// deeply` error past `MAX_PARSE_DEPTH`, never a stack overflow),
/// exit decrements it; combinator checkpoints restore the count
/// on rewind, so failed alternatives do not leak depth.
pub(crate) fn guarded<'a, O: 'a>(inner: BP<'a, O>) -> BP<'a, O> {
    let push = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        let span = extra.span();
        let state = &mut extra.state().0;
        state.depth += 1;
        if state.depth > crate::parser::recover::MAX_PARSE_DEPTH {
            state.depth -= 1;
            Err(SpikeError::at(
                span,
                "Syntax error: input nested too deeply.".to_string(),
            ))
        } else {
            Ok(())
        }
    });
    let pop = empty::<_, SpikeExtra>().try_map_with(|(), extra| {
        let depth = &mut extra.state().0.depth;
        *depth = depth.saturating_sub(1);
        Ok(())
    });
    push.ignore_then(inner).then_ignore(pop).boxed()
}

/// Boxed parser over the token slice with [`SpikeError`] diagnostics.
/// Boxing every builder boundary keeps grammar helper signatures
/// expressible; performance is irrelevant for a feasibility spike.
pub(crate) type BP<'a, O> = Boxed<'a, 'a, &'a [Token], O, SpikeExtra>;

/// Java-style `expecting X before Y.` message (mirrors
/// `Parser::expect` in the hand parser).
#[must_use]
pub(crate) fn expecting_message(expected: &'static str, found: &TokenKind) -> String {
    format!(
        "Syntax error: expecting {expected} before {}.",
        found.reference_found()
    )
}

/// Format a chumsky `expected_found` diagnostic in production style.
/// Shown by [`SpikeError`](super::error::SpikeError)'s `LabelError`
/// impl for failures the spike did not phrase itself (bare
/// `any()`/`end()`/alternative merges).
#[must_use]
pub(crate) fn expected_found_message<'a>(
    expected: impl IntoIterator<Item = DefaultExpected<'a, Token>>,
    found: Option<&Token>,
) -> String {
    let names: Vec<String> = expected
        .into_iter()
        .map(|e| match e {
            DefaultExpected::Token(t) => match t {
                chumsky::util::Maybe::Ref(r) => r.kind.reference_name().to_string(),
                chumsky::util::Maybe::Val(v) => v.kind.reference_name().to_string(),
            },
            DefaultExpected::EndOfInput => "end of program".to_string(),
            DefaultExpected::Any => "input".to_string(),
            DefaultExpected::SomethingElse => "something else".to_string(),
            _ => "nothing else".to_string(),
        })
        .collect();
    let found_text = found.map_or_else(
        || "end of program".to_string(),
        |t| t.kind.reference_found(),
    );
    match names.as_slice() {
        [] => format!("Syntax error: {found_text} is unexpected."),
        [only] => format!("Syntax error: expecting {only} before {found_text}."),
        many => format!(
            "Syntax error: expecting {} before {found_text}.",
            many.join(" or ")
        ),
    }
}

/// Token at `idx`, clamped to the trailing `Eof`.
#[must_use]
pub(crate) fn tok_at(ctx: &Ctx, idx: usize) -> &Token {
    &ctx[idx.min(ctx.len() - 1)]
}

/// Span that starts at `start` and ends where token index `end_idx`
/// begins (mirrors the hand parser's `span_thru` over its peek token).
#[must_use]
pub(crate) fn thru(ctx: &Ctx, start: Span, end_idx: usize) -> Span {
    let end = tok_at(ctx, end_idx).span.offset;
    Span {
        offset: start.offset,
        len: end.saturating_sub(start.offset),
        line: start.line,
        column: start.column,
    }
}

/// Discriminant of a token kind (the hand parser's `at()` test).
#[must_use]
pub(crate) fn discrim(kind: &TokenKind) -> Discriminant<TokenKind> {
    std::mem::discriminant(kind)
}

/// Match one token by predicate; failures carry the production
/// `expecting {expected} before {found}.` message at the found token.
///
/// Pending-aware (mirrors the hand parser’s `peek` over `pending`):
/// when the pending stack is non-empty its front is the next token
/// and input is not consumed; otherwise one input token is consumed.
/// This is what lets `>`-close splitting compose with every other
/// matcher (`=` leftovers reach the init parser, nested closes pop
/// successive `>`s) while `a >> b` outside type arguments still
/// lexes/matches as one shift token.
pub(crate) fn token_if<'a>(
    expected: &'static str,
    pred: impl Fn(&Token) -> bool + Clone + 'a,
) -> BP<'a, Token> {
    let pred_pending = pred.clone();
    let pending = empty::<_, SpikeExtra>().try_map_with(move |(), extra| {
        let span = extra.span();
        let state: &mut Vec<Token> = &mut extra.state().0.pending;
        match state.last() {
            Some(front) if pred_pending(front) => match state.pop() {
                Some(tok) => Ok(tok),
                None => Err(SpikeError::at(
                    span,
                    expecting_message(expected, &TokenKind::Eof),
                )),
            },
            Some(front) => Err(SpikeError::at(
                span,
                expecting_message(expected, &front.kind),
            )),
            None => Err(SpikeError::at(
                span,
                expecting_message(expected, &TokenKind::Eof),
            )),
        }
    });
    let pred_any = pred.clone();
    let real = any::<_, SpikeExtra>().try_map_with(move |tok: Token, extra| {
        let span = extra.span();
        if let Some(front) = extra.state().0.pending.last() {
            // Pending front blocks the input token (production
            // `peek` order): report the pending token, fail here.
            return Err(SpikeError::at(
                span,
                expecting_message(expected, &front.kind),
            ));
        }
        if pred_any(&tok) {
            Ok(tok)
        } else {
            Err(SpikeError::at(span, expecting_message(expected, &tok.kind)))
        }
    });
    choice_dyn(vec![pending.boxed(), real.boxed()])
}

/// Match one token kind (any payload), mirroring `Parser::at`.
pub(crate) fn kind_is<'a>(exemplar: &TokenKind) -> BP<'a, Token> {
    let want = discrim(exemplar);
    token_if(exemplar.reference_name(), move |t| discrim(&t.kind) == want)
}

/// Match an identifier token (declaration name position).
pub(crate) fn ident_tok<'a>() -> BP<'a, Token> {
    token_if("identifier", |t| matches!(t.kind, TokenKind::Ident(_)))
}

/// Text of an identifier token (`String::new()` for any other kind;
/// callers only pass tokens a matcher already accepted).
#[must_use]
pub(crate) fn ident_text(tok: &Token) -> String {
    match &tok.kind {
        TokenKind::Ident(s) => s.clone(),
        other => other.keyword_text().unwrap_or_default().to_string(),
    }
}

/// `true` for tokens that start a member name (mirrors
/// `Parser::is_name_start`).
#[must_use]
pub(crate) fn is_member_name(tok: &Token) -> bool {
    matches!(
        tok.kind,
        TokenKind::Ident(_)
            | TokenKind::Star
            | TokenKind::KwGet
            | TokenKind::KwSet
            | TokenKind::KwDefault
            | TokenKind::KwNamespace
    )
}

/// Member-name parser (after `.` / `..`): output is the name text.
/// Insert-recovery mirrors `parse_member_name`: on failure at a
/// terminator-class token, emit `expecting identifier …` there and
/// yield an empty name without consuming (the caller committed by
/// consuming the `.`/`::` already).
pub(crate) fn member_name<'a>(ctx: &Ctx) -> BP<'a, String> {
    let lookup = ctx.clone();
    let missing = terminator_peek(ctx)
        .ignore_then(empty::<_, SpikeExtra>())
        .validate(move |(), extra, emit| {
            let idx = extra.span().end;
            let found = tok_at(&lookup, idx);
            emit.emit(SpikeError::at(
                extra.span(),
                expecting_message("identifier", &found.kind),
            ));
            String::new()
        });
    token_if("identifier", is_member_name)
        .map(|t| match &t.kind {
            TokenKind::Ident(s) => s.clone(),
            TokenKind::Star => "*".to_string(),
            other => other.keyword_text().unwrap_or_default().to_string(),
        })
        .recover_with(chumsky::recovery::via_parser(missing))
        .boxed()
}

/// Lookahead for a token that cannot start an operand/name:
/// `;` `,` `)` `]` `}` or end of input.
pub(crate) fn terminator_peek<'a>(ctx: &Ctx) -> BP<'a, ()> {
    let _ = ctx;
    peek_if("operand", |t| {
        matches!(
            t.kind,
            TokenKind::Semi
                | TokenKind::Comma
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::Colon
        )
    })
    .ignored()
    .or(end().ignored())
    .boxed()
}

/// Insert-token recovery for an expected token: consume it when
/// present; otherwise emit the production `expecting …` diagnostic at
/// the current token and synthesize a dummy token in its place
/// (span = the found token's span).
pub(crate) fn expect_insert<'a>(ctx: &Ctx, exemplar: TokenKind) -> BP<'a, Token> {
    let expected = exemplar.reference_name();
    let lookup = ctx.clone();
    kind_is(&exemplar)
        .or_not()
        .validate(move |got, extra, emit| {
            if let Some(tok) = got {
                tok
            } else {
                let idx = extra.span().end;
                let found = tok_at(&lookup, idx).clone();
                emit.emit(SpikeError::at(
                    extra.span(),
                    expecting_message(expected, &found.kind),
                ));
                Token {
                    kind: exemplar.clone(),
                    span: found.span,
                    newline_before: false,
                }
            }
        })
        .boxed()
}

/// Statement terminator (mirrors `Parser::expect_terminator`):
/// consume `;`, or accept `}`/EOF/a preceding line break (ASI);
/// otherwise emit `expecting semicolon before …` and continue
/// without consuming (the enclosing statement-loop recovery then
/// skips the junk, as the hand parser's `skip_to_match` does).
pub(crate) fn terminator<'a>(ctx: &Ctx) -> BP<'a, ()> {
    let lookup = ctx.clone();
    let feeding_len = ctx.len() - 1;
    kind_is(&TokenKind::Semi)
        .to(true)
        .or(empty::<_, SpikeExtra>().to(false))
        .validate(move |present, extra, emit| {
            if !present {
                let idx = extra.span().end;
                let next = tok_at(&lookup, idx);
                let asi_ok = idx >= feeding_len
                    || matches!(next.kind, TokenKind::RBrace)
                    || next.newline_before;
                if !asi_ok {
                    emit.emit(SpikeError::at(
                        extra.span(),
                        expecting_message("semicolon", &next.kind),
                    ));
                }
            }
            present
        })
        .to(())
        .boxed()
}

/// Lookahead: succeed (consuming nothing) when the next token has the
/// exemplar's kind.
pub(crate) fn peek_kind<'a>(exemplar: &TokenKind) -> BP<'a, ()> {
    kind_is(exemplar).rewind().ignored().boxed()
}

/// Lookahead: succeed (consuming nothing) when the next token
/// satisfies `pred` (single-token lookahead: kind and/or
/// `newline_before`).
pub(crate) fn peek_if<'a>(
    expected: &'static str,
    pred: impl Fn(&Token) -> bool + Clone + 'a,
) -> BP<'a, Token> {
    token_if(expected, pred).rewind().boxed()
}

/// One-or-more separated by commas (mirrors the hand parser's
/// binding/field loops, which reject a missing first item).
pub(crate) fn separated1<'a, T: Clone + 'a>(
    first: BP<'a, T>,
    rest_item: BP<'a, T>,
) -> BP<'a, Vec<T>> {
    let rest = kind_is(&TokenKind::Comma)
        .ignore_then(rest_item)
        .repeated()
        .collect::<Vec<_>>();
    first
        .then(rest)
        .map(|(head, tail)| {
            let mut all = vec![head];
            all.extend(tail);
            all
        })
        .boxed()
}

/// Dynamic choice over boxed alternatives (first success wins;
/// chumsky choices rewind on failure, including emitted errors).
pub(crate) fn choice_dyn<'a, O: 'a>(parsers: Vec<BP<'a, O>>) -> BP<'a, O> {
    let mut iter = parsers.into_iter();
    let Some(first) = iter.next() else {
        return any::<_, SpikeExtra>()
            .try_map(|_tok, span| -> Result<O, SpikeError> {
                Err(SpikeError::at(
                    span,
                    "Syntax error: unexpected input.".to_string(),
                ))
            })
            .boxed();
    };
    let mut acc = first;
    for next in iter {
        acc = acc.or(next).boxed();
    }
    acc
}
