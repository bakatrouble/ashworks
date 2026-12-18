//! Spike simple statements (mirrors the hand parser's remaining
//! `stmt.rs` productions: jumps, throw, with, use, super-call,
//! import/include/namespace directives, labels, expression
//! statements).

use super::control::paren_expr;
use super::decl::pragma_item;
use super::error::SpikeError;
use super::postfix::args_parser;
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, expect_insert, expecting_message, ident_text,
    ident_tok, kind_is, peek_if, peek_kind, peek_map, separated1, take_next, terminator,
};

use super::types::dotted_name;
use crate::ast::{Expr, ExprKind, Import, Stmt};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// Span just past a statement keyword (the reference's debug position for
/// jumps, mirrors `parse_stmt::keyword_end`).
fn keyword_end(start: Span, keyword: &str) -> Span {
    Span {
        offset: start.offset + keyword.len(),
        len: 0,
        line: start.line,
        column: start.column + u32::try_from(keyword.len()).unwrap_or(0),
    }
}

pub(crate) fn return_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let value = peek_if("value", |t| {
        !matches!(t.kind, TokenKind::Semi | TokenKind::RBrace) && !t.newline_before
    })
    .ignore_then(expr)
    .or_not();
    kind_is(&TokenKind::KwReturn)
        .then(value)
        .then_ignore(terminator(ctx))
        .map(|(tok, expr)| Stmt::Return {
            expr,
            span: keyword_end(tok.span, "return"),
        })
        .boxed()
}

pub(crate) fn jump_stmt<'a>(ctx: &Ctx, is_break: bool) -> BP<'a, Stmt> {
    let kw = if is_break {
        kind_is(&TokenKind::KwBreak)
    } else {
        kind_is(&TokenKind::KwContinue)
    };
    let label = peek_if("identifier", |t| {
        matches!(t.kind, TokenKind::Ident(_)) && !t.newline_before
    })
    .ignore_then(ident_tok())
    .or_not()
    .map(|o| o.map(|tok| ident_text(&tok)));
    kw.then(label)
        .then_ignore(terminator(ctx))
        .map(move |(tok, label)| {
            if is_break {
                Stmt::Break {
                    label,
                    span: keyword_end(tok.span, "break"),
                }
            } else {
                Stmt::Continue {
                    label,
                    span: keyword_end(tok.span, "continue"),
                }
            }
        })
        .boxed()
}

pub(crate) fn throw_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwThrow)
        .ignore_then(expr)
        .then_ignore(terminator(ctx))
        .map(Stmt::Throw)
        .boxed()
}

pub(crate) fn with_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwWith)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b)
        .map(|(target, body)| Stmt::With {
            target,
            body: Box::new(body),
        })
        .boxed()
}

pub(crate) fn use_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    let pragma_form = kind_is(&TokenKind::KwUse)
        .ignore_then(separated1(pragma_item(), pragma_item()))
        .then_ignore(terminator(ctx))
        .map(Stmt::UsePragma);
    let with_use_namespace = kind_is(&TokenKind::KwUse)
        .ignore_then(kind_is(&TokenKind::KwNamespace))
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(path, _last_dot, start)| Stmt::UseNamespace {
            name: path,
            span: start,
        });
    choice_bp![with_use_namespace.boxed(), pragma_form.boxed(),]
}

pub(crate) fn super_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwSuper)
        .then(peek_kind(&TokenKind::LParen))
        .then_ignore(kind_is(&TokenKind::LParen))
        .then(args_parser(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(terminator(ctx))
        .map(|((tok, ()), args)| Stmt::SuperCall {
            args,
            span: tok.span,
        })
        .boxed()
}

pub(crate) fn import_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwImport)
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(path, last_dot, start)| {
            Stmt::Import(Import {
                path,
                span: start,
                last_dot,
            })
        })
        .boxed()
}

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
        let path = match peek_map(inp, |t| t.kind.clone()) {
            Some(TokenKind::Str(s)) => {
                take_next(inp);
                s
            }
            _ => {
                recovered = true;
                let idx = cursor_index(inp);
                let found = peek_map(inp, |t| t.kind.clone()).unwrap_or(TokenKind::Eof);
                errs.push(SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    expecting_message("stringliteral", &found),
                ));
                let mut adopted = String::new();
                loop {
                    match peek_map(inp, |t| t.kind.clone()) {
                        Some(TokenKind::Str(s)) => {
                            take_next(inp);
                            adopted = s;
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
            }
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
                    expecting_message("rightbrace", &found),
                ));
                while let Some(kind) = peek_map(inp, |t| t.kind.clone()) {
                    if matches!(kind, TokenKind::RBrace | TokenKind::Eof) {
                        break;
                    }
                    take_next(inp);
                }
                if peek_map(inp, |t| matches!(t.kind, TokenKind::Eof)).unwrap_or(false) {
                    let eof_tok = peek_map(inp, |t| t.clone());
                    let mut close = match eof_tok {
                        Some(tok) => tok,
                        None => {
                            let idx = cursor_index(inp);
                            super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx)
                                .clone()
                        }
                    };
                    close.kind = TokenKind::RBrace;
                    inp.state().pending.push(close);
                }
            }
            return Ok((Stmt::Include(path), errs));
        }
        inp.parse(term.clone())?;
        Ok((Stmt::Include(path), errs))
    })
    .validate(|(stmt, errs), _, emit| {
        for e in errs {
            emit.emit(e);
        }
        stmt
    })
    .boxed()
}

pub(crate) fn namespace_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwNamespace)
        .ignore_then(namespace_body(ctx, expr, false))
        .boxed()
}

/// Namespace definition body after the keyword (`name[= value];`;
/// `config namespace` takes no value in production — the spike
/// accepts the same optional value shape for both spellings).
pub(crate) fn namespace_body<'a>(ctx: &Ctx, expr: BP<'a, Expr>, is_config: bool) -> BP<'a, Stmt> {
    let value = kind_is(&TokenKind::Assign).ignore_then(expr).or_not();
    ident_tok()
        .then(value)
        .then_ignore(terminator(ctx))
        .map_with(move |(name_tok, value), extra| {
            let name = ident_text(&name_tok);
            if is_config {
                // In-source `config namespace` joins the config
                // set for later reads (mirrors the hand parser).
                extra.state().extra_config_ns.push(name.clone());
            }
            Stmt::NamespaceDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
                name,
                name_span: Some(name_tok.span),
                value,
                is_config,
                span: name_tok.span,
            }
        })
        .boxed()
}

/// Handwritten `skip_to_match` (`Parser.java:357-394`): skip to the
/// expected kind and consume it; `}`/EOF stop unconsumed, `;` is
/// consumed (unless matching `}`), `{` stops unconsumed.
fn skip_to_match<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    kind: &TokenKind,
) -> Option<Token> {
    let want = super::tokens::discrim(kind);
    loop {
        let peeked = peek_map(inp, |t| t.clone());
        let Some(tok) = peeked else { return None };
        if super::tokens::discrim(&tok.kind) == want {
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

/// Emit one diagnostic into the parser error stream at the current
/// parse point (generation order, not deferred to a validate tail).
fn emit_now<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    err: SpikeError,
) {
    let p = empty::<_, SpikeExtra>().validate(move |(), _, emit| {
        emit.emit(err.clone());
    });
    let _ = inp.parse(p);
}

/// Handwritten `expect(kind)` in recovery mode: record the
/// expecting-… diagnostic at the current token, then
/// `skip_to_match(kind)` and continue as if found.
fn expect_skip<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    kind: &TokenKind,
) {
    let at = peek_map(inp, |t| super::tokens::discrim(&t.kind))
        .is_some_and(|d| d == super::tokens::discrim(kind));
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

pub(crate) fn default_xml_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let term = terminator(ctx);
    let committed = super::decl::committed_expr(ctx, expr);
    custom::<_, &[Token], Stmt, SpikeExtra>(move |inp| {
        inp.parse(kind_is(&TokenKind::KwDefault))?;
        // `match(IDENTIFIER)` (`Parser.java:4229-4238`): the xml
        // error fires only when the word is not `xml` AND the next
        // token is `namespace`; namespace/assign matches cascade.
        let word = match peek_map(inp, |t| t.kind.clone()) {
            Some(TokenKind::Ident(s)) => {
                take_next(inp);
                s
            }
            _ => {
                let idx = cursor_index(inp);
                emit_now(
                    inp,
                    SpikeError::expecting(SimpleSpan::from(idx..idx), "identifier"),
                );
                skip_to_match(inp, &TokenKind::Ident(String::new())).map_or_else(
                    || String::new(),
                    |tok| match tok.kind {
                        TokenKind::Ident(s) => s,
                        _ => String::new(),
                    },
                )
            }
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
        let value = match inp.parse(committed.clone()) {
            Ok(v) => v,
            Err(_) => {
                // The failed operand's diagnostic is already in the
                // error stream (`via_parser`); skip and complete.
                let _ = skip_to_match(inp, &TokenKind::Ident(String::new()));
                let span = super::tokens::peek_span(inp);
                Expr::new(ExprKind::Ident(String::new()), span)
            }
        };
        inp.parse(term.clone())?;
        Ok(Stmt::DefaultXmlNamespace(value))
    })
    .boxed()
}

pub(crate) fn labeled_stmt<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let _ = ctx;
    ident_tok()
        .then_ignore(peek_kind(&TokenKind::Colon))
        .then_ignore(kind_is(&TokenKind::Colon))
        .then(stmt_b)
        .map(|(tok, body)| Stmt::Labeled {
            label: ident_text(&tok),
            body: Box::new(body),
        })
        .boxed()
}

/// Reference-like statement expressions (Java `isAttribute()` temps
/// plus array literals and parenthesized references): a stray `)`
/// or `]` after one reports `expecting identifier before …`.
fn reference_like(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Ident(_)
        | ExprKind::Qualified(_)
        | ExprKind::Member { .. }
        | ExprKind::Array(_) => true,
        ExprKind::Paren(items) if items.len() == 1 => reference_like(&items[0]),
        _ => false,
    }
}

pub(crate) fn expr_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let recovery = peek_if("expression", |t| t.kind.keyword_text().is_none())
        .ignore_then(super::postfix::recover_to_ident(expr.clone()));
    let expr = super::decl::committed_expr(
        ctx,
        expr.recover_with(chumsky::recovery::via_parser(recovery))
            .boxed(),
    );
    let term = terminator(ctx);
    custom::<_, &[Token], (Stmt, Option<(usize, &'static str)>), super::tokens::SpikeExtra>(
        move |inp| {
            let error_mark = inp.state().recovered_error;
            let expr = inp.parse(expr.clone())?;
            let error_changed = inp.state().recovered_error && !error_mark;
            let next = super::tokens::peek_map(inp, |t| {
                (
                    t.newline_before,
                    matches!(t.kind, TokenKind::Semi | TokenKind::RBrace),
                    matches!(t.kind, TokenKind::LBrace),
                    matches!(t.kind, TokenKind::Colon),
                    matches!(t.kind, TokenKind::RParen | TokenKind::RBracket),
                )
            });
            let prior_error = inp.state().recovered_error;
            let attr_like = matches!(
                expr.kind,
                ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. }
            );
            // Java `parseLabeledOrExpressionStatement`
            // (`Parser.java:3476-3493`): a colon after a non-identifier
            // expression parsed without errors is the Label error; the
            // substatement then parses as the labeled body.
            if matches!(next, Some((_, _, _, true, _)))
                && !error_changed
                && !matches!(expr.kind, ExprKind::Ident(_))
            {
                let idx = super::tokens::cursor_index(inp);
                inp.state().config_errors.push(SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    "Label must be a simple identifier.".to_string(),
                ));
                super::tokens::take_next(inp); // `:`
                let body = inp.parse(stmt_b.clone())?;
                return Ok((
                    Stmt::Labeled {
                        label: String::new(),
                        body: Box::new(body),
                    },
                    None,
                ));
            }
            // Attribute-like temp before `{`: no terminator check
            // (`Parser.java:4324`, `:4378-4389` default branch).
            if attr_like && matches!(next, Some((_, _, true, _, _))) {
                return Ok((Stmt::Expr(expr), None));
            }
            if prior_error && matches!(next, Some((false, false, _, _, _))) && attr_like {
                Ok((Stmt::Expr(expr), None))
            } else if prior_error && matches!(next, Some((false, false, _, _, _))) {
                let idx = super::tokens::cursor_index(inp);
                while super::tokens::peek_map(inp, |t| !matches!(t.kind, TokenKind::RBrace))
                    .unwrap_or(false)
                {
                    super::tokens::take_next(inp);
                }
                if super::tokens::peek_map(inp, |_| ()).is_some() {
                    super::tokens::take_next(inp);
                } else {
                    let mut close =
                        super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).clone();
                    close.kind = TokenKind::RBrace;
                    inp.state().pending.push(close);
                }
                Ok((Stmt::Expr(expr), Some((idx, "rightbrace"))))
            } else if reference_like(&expr) && matches!(next, Some((false, _, _, _, true))) {
                // Stray closer: identifier wording, then skip to `;`
                // (`skiperror(SEMICOLON)`, `{` left and re-injected).
                let idx = super::tokens::cursor_index(inp);
                loop {
                    match super::tokens::peek_map(inp, |t| t.kind.clone()) {
                        Some(TokenKind::Semi) => {
                            super::tokens::take_next(inp);
                            break;
                        }
                        Some(TokenKind::LBrace | TokenKind::RBrace | TokenKind::Eof) | None => {
                            break;
                        }
                        Some(_) => super::tokens::take_next(inp),
                    }
                }
                if super::tokens::peek_map(inp, |t| matches!(t.kind, TokenKind::LBrace))
                    .unwrap_or(false)
                {
                    let token = inp.peek_ref().cloned();
                    if let Some(token) = token {
                        inp.state().pending.push(token);
                    }
                }
                Ok((Stmt::Expr(expr), Some((idx, "identifier"))))
            } else {
                inp.parse(term.clone())?;
                Ok((Stmt::Expr(expr), None))
            }
        },
    )
    .validate(|(stmt, err), _, emit| {
        if let Some((idx, word)) = err {
            emit.emit(SpikeError::expecting(SimpleSpan::from(idx..idx), word));
        }
        stmt
    })
    .boxed()
}
