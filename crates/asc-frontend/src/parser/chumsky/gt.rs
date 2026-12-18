//! `>` type-argument close with token splitting (split from
//! `tokens_stmt` for the layout cap).

use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, cursor_index, emit_now, peek_map, state_ctx, take_next, tok_at,
};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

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
    let tok = peek_map(inp, std::clone::Clone::clone)?;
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
        let found = peek_map(inp, std::clone::Clone::clone)
            .unwrap_or_else(|| tok_at(state_ctx(inp.state()), idx).clone());
        emit_now(
            inp,
            SpikeError::expecting(SimpleSpan::from(idx..idx), "greaterthan"),
        );
        while let Some(kind) = peek_map(inp, |t| t.kind.clone()) {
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
