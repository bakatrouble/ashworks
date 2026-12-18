//! Statement-level token helpers (terminator/ASI, expect-insert and
//! repetition guards), split from the core token state for the layout cap.

use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, Tok, cursor_index, discrim, expecting_message, kind_is, peek_map,
    state_ctx, take_next, tok_at, token_if,
};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

pub(crate) fn ident_tok<'a>() -> impl Parser<'a, &'a [Token], Tok<'a>, SpikeExtra> + Clone + 'a {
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
    let missing = terminator_peek(ctx)
        .ignore_then(empty::<_, SpikeExtra>())
        .validate(|(), _, _emit| String::new());
    token_if("identifier", is_member_name)
        .map(|t| match &t.kind {
            TokenKind::Ident(s) => s.clone(),
            TokenKind::Star => "*".to_string(),
            other => other.keyword_text().unwrap_or_default().to_string(),
        })
        .recover_with(chumsky::recovery::via_parser(missing))
        .boxed()
}

/// Emit one diagnostic into the parser error stream at the current
/// parse point (generation order, not deferred to a validate tail).
pub(crate) fn emit_now<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    err: SpikeError,
) {
    let p = empty::<_, SpikeExtra>().validate(move |(), _, emit| {
        emit.emit(err.clone());
    });
    let _ = inp.parse(p);
}

/// Handwritten `skip_to_match` (`Parser.java:357-394`): skip to the
/// expected kind and consume it; `}`/EOF stop unconsumed, `;` is
/// consumed (unless matching `}`), `{` stops unconsumed.
pub(crate) fn skip_to_match<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    kind: &TokenKind,
) -> Option<Token> {
    let want = discrim(kind);
    loop {
        let peeked = peek_map(inp, |t| t.clone());
        let Some(tok) = peeked else { return None };
        if discrim(&tok.kind) == want {
            take_next(inp);
            return Some(tok);
        }
        match &tok.kind {
            TokenKind::Eof | TokenKind::RBrace => return None,
            TokenKind::Semi if !matches!(kind, TokenKind::RBrace) => {
                take_next(inp);
                return None;
            }
            TokenKind::LBrace if !matches!(kind, TokenKind::RBrace) => return None,
            _ => take_next(inp),
        }
    }
}

/// Handwritten `expect(kind)` in recovery mode: record the
/// expecting-… diagnostic at the current token, then
/// `skip_to_match(kind)` and continue as if found.
pub(crate) fn expect_skip<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    kind: &TokenKind,
) {
    let at = peek_map(inp, |t| discrim(&t.kind)).is_some_and(|d| d == discrim(kind));
    if at {
        take_next(inp);
        return;
    }
    let idx = cursor_index(inp);
    emit_now(
        inp,
        SpikeError::expecting(SimpleSpan::from(idx..idx), kind.reference_name()),
    );
    let _ = skip_to_match(inp, kind);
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
pub(crate) fn expect_insert<'a>(_ctx: &Ctx, exemplar: TokenKind) -> BP<'a, Tok<'a>> {
    let expected = exemplar.reference_name();
    kind_is(&exemplar)
        .or_not()
        .validate(move |got, extra, emit| {
            if let Some(tok) = got {
                tok
            } else {
                let idx = extra.span().end;
                let found_span = tok_at(state_ctx(extra.state()), idx).span;
                emit.emit(SpikeError::expecting(extra.span(), expected));
                Tok::Owned(Token {
                    kind: exemplar.clone(),
                    span: found_span,
                    newline_before: false,
                })
            }
        })
        .boxed()
}

/// Statement terminator (mirrors `Parser::expect_terminator`):
/// consume `;`, or accept `}`/EOF/a preceding line break (ASI);
/// otherwise emit `expecting semicolon before …` and continue
/// without consuming (the enclosing statement-loop recovery then
/// skips the junk, as the hand parser's `skip_to_match` does).
pub(crate) fn terminator<'a>(_ctx: &Ctx) -> BP<'a, ()> {
    let consume_semi = custom::<_, &[Token], Option<usize>, SpikeExtra>(move |inp| {
        let start = cursor_index(inp);
        let next = peek_map(inp, |t| {
            (
                matches!(t.kind, TokenKind::Semi),
                matches!(t.kind, TokenKind::RBrace),
                t.newline_before,
            )
        });
        if matches!(next, Some((true, _, _))) {
            take_next(inp);
            return Ok(None);
        }
        if next.is_none() || matches!(next, Some((_, true, _) | (_, _, true))) {
            return Ok(None);
        }
        loop {
            match peek_map(inp, |t| discrim(&t.kind)) {
                Some(kind) if kind == discrim(&TokenKind::Semi) => {
                    take_next(inp);
                    break;
                }
                Some(kind)
                    if kind != discrim(&TokenKind::LBrace)
                        && kind != discrim(&TokenKind::RBrace) =>
                {
                    take_next(inp);
                }
                Some(kind) if kind == discrim(&TokenKind::LBrace) => {
                    let token = inp
                        .state()
                        .pending
                        .last()
                        .cloned()
                        .or_else(|| inp.peek_ref().cloned());
                    if let Some(token) = token {
                        inp.state().pending.push(token);
                    }
                    break;
                }
                _ => break,
            }
        }
        Ok(Some(start))
    });
    consume_semi
        .validate(move |error_at: Option<usize>, extra, emit| {
            if let Some(idx) = error_at {
                extra.state().recovered_error = true;
                emit.emit(SpikeError::expecting(
                    SimpleSpan::from(idx..idx),
                    "semicolon",
                ));
            }
        })
        .to(())
        .boxed()
}

/// Lookahead: succeed (consuming nothing) when the next token has the
/// exemplar's kind.
pub(crate) fn peek_kind<'a>(exemplar: &TokenKind) -> BP<'a, ()> {
    let want = discrim(exemplar);
    peek_if(exemplar.reference_name(), move |t| discrim(&t.kind) == want)
        .ignored()
        .boxed()
}

/// Lookahead: succeed (consuming nothing) when the next token
/// satisfies `pred` (single-token lookahead: kind and/or
/// `newline_before`). Never advances the cursor.
pub(crate) fn peek_if<'a>(
    expected: &'static str,
    pred: impl Fn(&Token) -> bool + Clone + 'a,
) -> impl Parser<'a, &'a [Token], Tok<'a>, SpikeExtra> + Clone + 'a {
    custom::<_, &[Token], Tok<'a>, SpikeExtra>(move |inp| {
        if inp.state().pending.last().is_some() {
            let cursor = inp.cursor();
            let span = inp.span_since(&cursor);
            let state = &mut *inp.state();
            if let Some(front) = state.pending.last() {
                if pred(front) {
                    return Ok(Tok::Owned(front.clone()));
                }
                let message = expecting_message(expected, &front.kind);
                return Err(SpikeError::text(span, message));
            }
        }
        if let Some(tok) = inp.peek_ref()
            && pred(tok)
        {
            return Ok(Tok::Ref(tok));
        }
        let cursor = inp.cursor();
        let span = inp.span_since(&cursor);
        Err(SpikeError::expecting(span, expected))
    })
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

/// Fixed-arity choice over boxed parsers using chumsky's tuple choice
/// (no nested `.or().boxed()` error-routing layers).
macro_rules! choice_bp {
    ($($p:expr),+ $(,)?) => {
        chumsky::primitive::choice(($($p,)+)).boxed()
    };
}
pub(crate) use choice_bp;

/// `true` for tokens that can close a type-argument list (the hand
/// parser's `expect_gt_close` set).
#[must_use]
fn is_gt_class(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Gt
            | TokenKind::Shr
            | TokenKind::ShrU
            | TokenKind::GtEq
            | TokenKind::ShrAssign
            | TokenKind::ShrUAssign
    )
}

/// Consume one `>` close from `tok`, pushing any remainder onto
/// the pending stack (mirrors `Parser::expect_gt_close` splitting
/// `>>`/`>>>`/`>=`/`>>=`/`>>>=`; LIFO like `inject`/`peek`).
fn split_gt_close(tok: &Token, pending: &mut super::tokens::RollbackStack<Token>) -> Token {
    let synth = |kind: TokenKind| Token {
        kind,
        span: tok.span,
        newline_before: false,
    };
    match &tok.kind {
        TokenKind::Shr => {
            pending.push(synth(TokenKind::Gt));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrU => {
            pending.push(synth(TokenKind::Gt));
            pending.push(synth(TokenKind::Gt));
            synth(TokenKind::Gt)
        }
        TokenKind::GtEq => {
            pending.push(synth(TokenKind::Assign));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrAssign => {
            pending.push(synth(TokenKind::GtEq));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrUAssign => {
            pending.push(synth(TokenKind::ShrAssign));
            synth(TokenKind::Gt)
        }
        _ => tok.clone(),
    }
}

/// Consume one gt-class close (pending stack first, then the input
/// slice), splitting multi-char tokens. Returns the consumed token
/// kind's span token when present.
fn take_gt_close<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
) -> Option<Token> {
    if let Some(front) = inp.state().pending.last() {
        if is_gt_class(&front.kind) {
            let tok = inp.state().pending.pop()?;
            let state = &mut inp.state().pending;
            return Some(split_gt_close(&tok, state));
        }
        return None;
    }
    let tok = peek_map(inp, |t| t.clone())?;
    if is_gt_class(&tok.kind) {
        take_next(inp);
        let state = &mut inp.state().pending;
        Some(split_gt_close(&tok, state))
    } else {
        None
    }
}

/// One `>` closing type arguments, with token splitting (mirrors
/// `Parser::expect_gt_close` + `missing_gt_close`): a multi-character
/// token (`>>`, `>>>`, `>=`, `>>=`, `>>>=`) closes one argument list
/// and pushes its remainder onto the pending stack. When no close
/// is present, record the greaterthan diagnostic and skip to the
/// next gt-class token (consuming it), stopping unconsumed at
/// `{`/`}`/EOF and consuming a `;`.
pub(crate) fn gt_close<'a>(_ctx: &Ctx) -> BP<'a, super::tokens::Tok<'a>> {
    custom::<_, &[Token], super::tokens::Tok<'a>, super::tokens::SpikeExtra>(move |inp| {
        if inp.state().depth_aborting {
            let idx = inp.state().depth_trip_at;
            return Err(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Syntax error: input nested too deeply.".to_string(),
            ));
        }
        if let Some(tok) = take_gt_close(inp) {
            return Ok(super::tokens::Tok::Owned(tok));
        }
        let idx = cursor_index(inp);
        let found = peek_map(inp, |t| t.clone())
            .unwrap_or_else(|| tok_at(state_ctx(inp.state()), idx).clone());
        emit_now(
            inp,
            SpikeError::expecting(SimpleSpan::from(idx..idx), "greaterthan"),
        );
        loop {
            let Some(kind) = peek_map(inp, |t| t.kind.clone()) else {
                break;
            };
            if is_gt_class(&kind) {
                let _ = take_gt_close(inp);
                break;
            }
            match kind {
                TokenKind::Eof | TokenKind::RBrace | TokenKind::LBrace => break,
                TokenKind::Semi => {
                    take_next(inp);
                    break;
                }
                _ => take_next(inp),
            }
        }
        Ok(super::tokens::Tok::Owned(Token {
            kind: TokenKind::Gt,
            span: found.span,
            newline_before: false,
        }))
    })
    .boxed()
}
