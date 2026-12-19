//! `include` / `default xml namespace` directive statements
//! (split from `simple` for the layout cap).

use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, cursor_index, emit_now, expect_skip, expecting_message, kind_is, peek_map,
    skip_to_match, take_next, terminator,
};
use crate::ast::{Expr, ExprKind, Stmt, StmtKind};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

pub(crate) fn include_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    let term = terminator(ctx);
    custom::<_, &[Token], (Stmt, Vec<SpikeError>), SpikeExtra>(move |inp| {
        let mut errs: Vec<SpikeError> = Vec::new();
        inp.parse(kind_is(&TokenKind::KwInclude))?;
        // Filespec (mirrors the hand `include_path`,
        // `Parser.java:4771-4779`): a string shifts; anything else is
        // the stringliteral diagnostic, then `skip_to_match` adopts
        // the next string if one appears before a boundary.
        let mut recovered = false;
        let src = super::tokens::state_ctx(inp.state()).src.clone();
        let path = if let Some(TokenKind::Str(span)) = peek_map(inp, |t| t.kind.clone()) {
            take_next(inp);
            crate::lexer::string::decode_string_escapes(span.text(&src)).into_owned()
        } else {
            recovered = true;
            let idx = cursor_index(inp);
            let found = peek_map(inp, |t| t.kind.clone()).unwrap_or(TokenKind::Eof);
            errs.push(SpikeError::text(
                SimpleSpan::from(idx..idx),
                expecting_message("stringliteral", &found, &src),
            ));
            let mut adopted = String::new();
            loop {
                match peek_map(inp, |t| t.kind.clone()) {
                    Some(TokenKind::Str(span)) => {
                        take_next(inp);
                        adopted = crate::lexer::string::decode_string_escapes(span.text(&src))
                            .into_owned();
                        break;
                    }
                    Some(TokenKind::Eof | TokenKind::RBrace | TokenKind::LBrace) | None => {
                        break;
                    }
                    Some(TokenKind::Semi) => {
                        take_next(inp);
                        break;
                    }
                    Some(_) => take_next(inp),
                }
            }
            adopted
        };
        if recovered {
            // No filespec: the directive ends the block like Java
            // (`parseDirectives` break): report the missing `}`,
            // skip to it, and re-inject the close at end of input.
            let at_block_end = peek_map(inp, |t| {
                matches!(t.kind, TokenKind::RBrace | TokenKind::Eof)
            })
            .unwrap_or(true);
            if !at_block_end {
                let idx = cursor_index(inp);
                let found = peek_map(inp, |t| t.kind.clone()).unwrap_or(TokenKind::Eof);
                errs.push(SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    expecting_message("rightbrace", &found, &src),
                ));
                while let Some(kind) = peek_map(inp, |t| t.kind.clone()) {
                    if matches!(kind, TokenKind::RBrace | TokenKind::Eof) {
                        break;
                    }
                    take_next(inp);
                }
                if peek_map(inp, |t| matches!(t.kind, TokenKind::Eof)).unwrap_or(false) {
                    let eof_tok = peek_map(inp, std::clone::Clone::clone);
                    let mut close = if let Some(tok) = eof_tok {
                        tok
                    } else {
                        let idx = cursor_index(inp);
                        super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).clone()
                    };
                    close.kind = TokenKind::RBrace;
                    inp.state().pending.push(close);
                }
            }
            return Ok((Stmt::new(StmtKind::Include(path)), errs));
        }
        inp.parse(term.clone())?;
        Ok((Stmt::new(StmtKind::Include(path)), errs))
    })
    .validate(|(stmt, errs), _, emit| {
        for e in errs {
            emit.emit(e);
        }
        stmt
    })
    .boxed()
}

pub(crate) fn default_xml_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let term = terminator(ctx);
    let committed = super::decl::committed_expr(ctx, expr);
    custom::<_, &[Token], Stmt, SpikeExtra>(move |inp| {
        inp.parse(kind_is(&TokenKind::KwDefault))?;
        // `match(IDENTIFIER)` (`Parser.java:4229-4238`): the xml
        // error fires only when the word is not `xml` AND the next
        // token is `namespace`; namespace/assign matches cascade.
        let word = if let Some(TokenKind::Ident(s)) = peek_map(inp, |t| t.kind.clone()) {
            take_next(inp);
            s
        } else {
            let idx = cursor_index(inp);
            emit_now(
                inp,
                SpikeError::expecting(SimpleSpan::from(idx..idx), "identifier"),
            );
            skip_to_match(inp, &TokenKind::Ident(flex_ids::Symbol::empty())).map_or_else(
                flex_ids::Symbol::empty,
                |tok| match tok.kind {
                    TokenKind::Ident(s) => s,
                    _ => flex_ids::Symbol::empty(),
                },
            )
        };
        if word != "xml"
            && peek_map(inp, |t| matches!(t.kind, TokenKind::KwNamespace)).unwrap_or(false)
        {
            let idx = cursor_index(inp);
            emit_now(
                inp,
                SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    "Syntax error: expecting xml before namespace.".to_string(),
                ),
            );
        }
        expect_skip(inp, &TokenKind::KwNamespace);
        expect_skip(inp, &TokenKind::Assign);
        // Value expression with missing-operand recovery (mirrors
        // `missing_primary_operand`): a hard expression failure is
        // reported once, junk skips to the next identifier, and the
        // directive completes with a placeholder.
        let value = if let Ok(v) = inp.parse(committed.clone()) {
            v
        } else {
            // The failed operand's diagnostic is already in the
            // error stream (`via_parser`); skip and complete.
            let _ = skip_to_match(inp, &TokenKind::Ident(flex_ids::Symbol::empty()));
            let span = super::tokens::peek_span(inp);
            Expr::new(ExprKind::Ident(flex_ids::Symbol::empty()), span)
        };
        inp.parse(term.clone())?;
        Ok(Stmt::new(StmtKind::DefaultXmlNamespace(value)))
    })
    .boxed()
}
