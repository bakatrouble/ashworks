//! Missing-operand recovery parsers for the Chumsky grammar (mirrors the
//! hand parser's `missing_primary_operand` and `skip_to_match`).

use super::error::SpikeError;
use super::tokens::{BP, Ctx, SpikeExtra, peek_map, peek_span, take_next, terminator_peek, tok_at};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// Missing-operand recovery after a committed `=` at any token
/// (mirrors the hand parser's `parse_assign` → `missing_primary_operand`).
/// The failed operand's own diagnostic is emitted by `via_parser`; this
/// parser skips junk like `skip_to_match(identifier)` and supplies the
/// placeholder so the enclosing assignment still completes.
pub(crate) fn any_missing_operand<'a>() -> BP<'a, crate::ast::Expr> {
    custom::<_, &[Token], Span, SpikeExtra>(|inp| {
        loop {
            let stop = match peek_map(inp, |t| t.kind.clone()) {
                None | Some(TokenKind::Eof | TokenKind::RBrace | TokenKind::LBrace) => true,
                Some(TokenKind::Ident(_)) => {
                    // `skip_to_match(Ident)` adopts and consumes the name.
                    take_next(inp);
                    true
                }
                Some(TokenKind::Semi) => {
                    take_next(inp);
                    true
                }
                Some(_) => false,
            };
            if stop {
                break;
            }
            take_next(inp);
        }
        Ok(peek_span(inp))
    })
    .map(|span| crate::ast::Expr::new(crate::ast::ExprKind::Error(String::new()), span))
    .boxed()
}

/// Missing-operand recovery at end of input only (mirrors
/// `parse_args` reporting the operand error before the `)` error
/// at EOF): emits `expecting identifier …` at EOF and yields an
/// `Error` placeholder without consuming input.
pub(crate) fn eof_missing_operand<'a>(_ctx: &Ctx) -> BP<'a, crate::ast::Expr> {
    end()
        .ignore_then(empty::<_, SpikeExtra>())
        .validate(move |(), extra, emit| {
            let idx = extra.span().end;
            let found = tok_at(super::tokens::state_ctx(extra.state()), idx).clone();
            emit.emit(SpikeError::expecting(extra.span(), "identifier"));
            found.span
        })
        .map(|span| crate::ast::Expr::new(crate::ast::ExprKind::Error(String::new()), span))
        .boxed()
}

/// Missing-operand recovery expression at terminator-class tokens.
/// `recover_with` emits the failed operand's diagnostic; this parser
/// supplies only the placeholder, without emitting it a second time.
pub(crate) fn missing_operand_expr<'a>(ctx: &Ctx) -> BP<'a, crate::ast::Expr> {
    terminator_peek(ctx)
        .ignore_then(custom::<_, &[Token], Span, SpikeExtra>(|inp| {
            // Mirror the hand parser's `missing_primary_operand` →
            // `skip_to_match(identifier)`: consume junk up to the next
            // identifier, stopping at `;`, `{`, `}` or EOF. This is what
            // lets the enclosing `expect(RPAREN)` report its own diagnostic
            // at EOF instead of silently consuming a present `)`.
            let mut first = true;
            loop {
                let stop = match peek_map(inp, |t| t.kind.clone()) {
                    None
                    | Some(
                        TokenKind::Eof
                        | TokenKind::RBrace
                        | TokenKind::LBrace
                        | TokenKind::Ident(_),
                    ) => true,
                    // A `;` directly after the operator is the statement's
                    // own terminator: leave it for the terminator parser so
                    // the next statement survives. Only junk skipped past a
                    // closer consumes a following `;` (Java skip_to_match).
                    Some(TokenKind::Semi) if first => true,
                    Some(TokenKind::Semi) => {
                        take_next(inp);
                        true
                    }
                    Some(_) => false,
                };
                if stop {
                    break;
                }
                take_next(inp);
                first = false;
            }
            Ok(peek_span(inp))
        }))
        .map(|span| crate::ast::Expr::new(crate::ast::ExprKind::Error(String::new()), span))
        .boxed()
}
