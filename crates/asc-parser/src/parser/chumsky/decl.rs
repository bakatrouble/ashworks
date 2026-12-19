//! Spike declaration fragments shared by expressions and statements:
//! function heads (name/accessor/params/return type), parameters,
//! variable bindings, and pragma items. Mirrors the hand parser's
//! `decl.rs` subset (no attributes — see the migration doc).

use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, expect_insert, ident_text, ident_tok, kind_is, peek_if,
    peek_span, terminator_peek, tok_at, token_if,
};

use super::types::committed_type;
use crate::ast::{Expr, ExprKind, FunctionSig, Param, PragmaArg, PragmaItem, TypeRef, VarBinding};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// `function` head after the keyword: optional `get`/`set`, optional
/// name, parameter list, optional return type.
pub(crate) struct FunctionHead {
    pub(crate) name: Option<flex_ids::Symbol>,
    pub(crate) name_span: Option<Span>,
    pub(crate) sig: FunctionSig,
    pub(crate) getter: bool,
    pub(crate) setter: bool,
}

fn accessor_parser<'a>() -> BP<'a, (bool, bool)> {
    // Accessor only when `get`/`set` is followed by an identifier
    // (mirrors `parse_function_head`); otherwise the word is the name.
    let get = kind_is(&TokenKind::KwGet)
        .then_ignore(peek_if("identifier", |t| {
            matches!(t.kind, TokenKind::Ident(_))
        }))
        .to((true, false));
    let set = kind_is(&TokenKind::KwSet)
        .then_ignore(peek_if("identifier", |t| {
            matches!(t.kind, TokenKind::Ident(_))
        }))
        .to((false, true));
    choice_bp![
        get.boxed(),
        set.boxed(),
        empty::<_, super::tokens::SpikeExtra>()
            .to((false, false))
            .boxed(),
    ]
}

fn head_name_parser<'a>() -> BP<'a, (Option<flex_ids::Symbol>, Option<Span>)> {
    let ident = ident_tok().map(|tok| (Some(ident_text(&tok)), Some(tok.span)));
    let kw_name = token_if("identifier", |t| {
        matches!(t.kind, TokenKind::KwGet | TokenKind::KwSet)
    })
    .map(|tok| (Some(ident_text(&tok)), Some(tok.span)));
    choice_bp![
        ident.boxed(),
        kw_name.boxed(),
        empty::<_, super::tokens::SpikeExtra>()
            .to((None, None))
            .boxed(),
    ]
}

/// Parameter type after `:`: a type, or — for a reserved word (other
/// than `void`) — the production `… is not a valid type.` diagnostic
/// with the keyword consumed and no annotation.
fn param_type<'a>(ctx: &Ctx) -> BP<'a, Option<TypeRef>> {
    let keyword_bad = token_if("type", |t| {
        t.kind.keyword_text().is_some() && !matches!(t.kind, TokenKind::KwVoid)
    })
    .validate(|tok, extra, emit| {
        emit.emit(SpikeError::at(
            extra.span(),
            format!(
                "Syntax error: {} is not a valid type.",
                tok.kind.reference_name()
            ),
        ));
        tok
    })
    .map(|_| None);
    let good = committed_type(ctx).map(Some);
    choice_bp![keyword_bad.boxed(), good.boxed(),]
}

/// Insert-recovery for a missing parameter name (mirrors
/// `expect_ident` in `parse_param`): at any token other than `)`
/// (the empty-parameter-list stop) or end of input, emit the
/// production `expecting identifier before …` diagnostic and yield
/// an empty name without consuming, so the parameter list can
/// continue to its (also recovered) `)` instead of drowning the
/// identifier diagnostic in the `)` one.
fn dummy_param_name<'a>(_ctx: &Ctx) -> BP<'a, super::tokens::Tok<'a>> {
    peek_if("parameter", |t| !matches!(t.kind, TokenKind::RParen))
        .ignore_then(
            empty::<_, super::tokens::SpikeExtra>().map_with(move |(), extra| {
                let idx = extra.span().end;
                let found = tok_at(super::tokens::state_ctx(extra.state()), idx).clone();
                super::tokens::Tok::Owned(Token {
                    kind: TokenKind::Ident(flex_ids::Symbol::empty()),
                    span: found.span,
                    newline_before: false,
                })
            }),
        )
        .boxed()
}

/// An operand in a committed position (after `=` in a binding or
/// parameter default): production parses the expression
/// unconditionally, so a missing operand at a terminator-class
/// token is its `expecting identifier before …` (missing-primary)
/// diagnostic and parsing continues with an empty name. Deeper
/// failures keep the speculative error (and the caller's `or_not`
/// rewind), preserving existing recovery behaviour elsewhere.
pub(crate) fn committed_expr<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Expr> {
    let dummy = terminator_peek(ctx).ignore_then(empty::<_, super::tokens::SpikeExtra>().map_with(
        move |(), extra| {
            let idx = extra.span().end;
            let found = tok_at(super::tokens::state_ctx(extra.state()), idx).clone();
            Expr::new(ExprKind::Ident(flex_ids::Symbol::empty()), found.span)
        },
    ));
    let parser = expr
        .recover_with(chumsky::recovery::via_parser(dummy))
        .boxed();
    custom::<_, &[Token], (Expr, Option<usize>), super::tokens::SpikeExtra>(move |inp| {
        let start = super::tokens::cursor_index(inp);
        let trips = inp.state().depth_trips;
        let result = inp.parse(parser.clone());
        if inp.state().depth_trips == trips {
            return result.map(|expr| (expr, None));
        }
        let depth_at = inp.state().depth_trip_at;
        inp.state().depth_aborting = false;
        while super::tokens::peek_map(inp, |t| {
            !matches!(
                t.kind,
                TokenKind::Semi | TokenKind::RBrace | TokenKind::RParen
            )
        })
        .unwrap_or(false)
        {
            super::tokens::take_next(inp);
        }
        let span = tok_at(super::tokens::state_ctx(inp.state()), start).span;
        Ok((
            Expr::new(ExprKind::Ident(flex_ids::Symbol::empty()), span),
            Some(depth_at),
        ))
    })
    .validate(|(expr, depth), _, emit| {
        if let Some(idx) = depth {
            emit.emit(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Syntax error: input nested too deeply.".to_string(),
            ));
        }
        expr
    })
    .boxed()
}

/// One formal parameter (`[...rest] name[: Type][= default]`).
pub(crate) fn param_parser<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Param> {
    let rest = kind_is(&TokenKind::DotDotDot)
        .to(true)
        .or(empty::<_, super::tokens::SpikeExtra>().to(false));
    let ty = kind_is(&TokenKind::Colon)
        .ignore_then(param_type(ctx))
        .or_not()
        .map(Option::flatten);
    let default = kind_is(&TokenKind::Assign)
        .ignore_then(committed_expr(ctx, expr))
        .or_not();
    let name = ident_tok().recover_with(chumsky::recovery::via_parser(dummy_param_name(ctx)));
    rest.then(name)
        .then(ty)
        .then(default)
        .map(|(((rest, name_tok), ty), default)| Param {
            id: crate::ast::UNNUMBERED_NODE,
            name: ident_text(&name_tok),
            span: name_tok.span,
            ty,
            default,
            rest,
        })
        .boxed()
}

/// Span of the next token without consuming it. Used to record the
/// `no_return_span` lint position after a function's `)` exactly as the
/// handwritten parser does (`close_span`, token after `)`).
fn current_span<'a>() -> BP<'a, Span> {
    custom::<_, &[Token], Span, SpikeExtra>(|inp| Ok(peek_span(inp))).boxed()
}

/// Match a closing parenthesis, skipping malformed tokens just as
/// the handwritten parser's `skip_to_match` does.
pub(crate) fn close_paren<'a>() -> BP<'a, ()> {
    close_delimiter(TokenKind::RParen, "rightparen")
}

pub(crate) fn close_delimiter<'a>(closing: TokenKind, name: &'static str) -> BP<'a, ()> {
    custom::<_, &[Token], Option<usize>, super::tokens::SpikeExtra>(move |inp| {
        let start = super::tokens::cursor_index(inp);
        let mut missing = false;
        loop {
            match super::tokens::peek_map(inp, |tok| {
                if std::mem::discriminant(&tok.kind) == std::mem::discriminant(&closing) {
                    0
                } else {
                    match tok.kind {
                        TokenKind::LBrace | TokenKind::RBrace => 1,
                        TokenKind::Semi => 2,
                        _ => 3,
                    }
                }
            }) {
                Some(0) => {
                    super::tokens::take_next(inp);
                    break;
                }
                Some(2) => {
                    missing = true;
                    super::tokens::take_next(inp);
                    break;
                }
                Some(3) => {
                    missing = true;
                    super::tokens::take_next(inp);
                }
                _ => {
                    missing = true;
                    break;
                }
            }
        }
        Ok(missing.then_some(start))
    })
    .validate(move |idx, _, emit| {
        if let Some(idx) = idx {
            emit.emit(SpikeError::expecting(SimpleSpan::from(idx..idx), name));
        }
    })
    .boxed()
}

/// Function head. When `decl` is set, a missing name emits the
/// production `expecting identifier before …` diagnostic at the
/// name position (the hand parser's declaration-name check).
pub(crate) fn function_head<'a>(ctx: &Ctx, expr: BP<'a, Expr>, decl: bool) -> BP<'a, FunctionHead> {
    let params = param_parser(ctx, expr.clone())
        .separated_by(kind_is(&TokenKind::Comma))
        .allow_trailing()
        .collect::<Vec<_>>();
    let paren_params = expect_insert(ctx, TokenKind::LParen)
        .ignore_then(params)
        .then(current_span()) // the `)` token (lint `no_return_span` anchor)
        .then_ignore(close_paren())
        .then(current_span()); // token after `)` (the reference's mark)
    let return_type = kind_is(&TokenKind::Colon)
        .ignore_then(committed_type(ctx))
        .or_not();
    let assembled = accessor_parser()
        .then(head_name_parser())
        .then(paren_params)
        .then(return_type)
        .map(|parts| {
            let (
                (((getter, setter), (name, name_span)), ((params, close_span), after)),
                return_type,
            ) = parts;
            let no_return_span = if return_type.is_none() {
                if after.line == close_span.line && after.column >= 2 {
                    Some(Span {
                        offset: after.offset.saturating_sub(2),
                        len: 0,
                        line: after.line,
                        column: after.column - 2,
                    })
                } else {
                    Some(close_span)
                }
            } else {
                None
            };
            FunctionHead {
                name,
                name_span,
                sig: FunctionSig {
                    params,
                    return_type,
                    no_return_span,
                },
                getter,
                setter,
            }
        });
    if !decl {
        return assembled.boxed();
    }
    assembled
        .validate(move |head: FunctionHead, extra, emit| {
            if head.name.is_none() {
                let mut span = extra.span();
                span.end = span.start;
                emit.emit(SpikeError::expecting(span, "identifier"));
            }
            head
        })
        .boxed()
}

/// One variable binding (`name[: Type][= init]`), no terminator.
pub(crate) fn var_binding<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, VarBinding> {
    let ty = kind_is(&TokenKind::Colon)
        .ignore_then(committed_type(ctx))
        .or_not();
    let init = kind_is(&TokenKind::Assign)
        .ignore_then(committed_expr(ctx, expr))
        .or_not();
    ident_tok()
        .then(ty)
        .then(init)
        .map(|((name_tok, ty), init)| VarBinding {
            id: crate::ast::UNNUMBERED_NODE,
            name: ident_text(&name_tok),
            span: name_tok.span,
            ty,
            init,
        })
        .boxed()
}

/// One pragma item argument, when present.
fn pragma_arg<'a>() -> BP<'a, Option<PragmaArg>> {
    let b_true = kind_is(&TokenKind::KwTrue).to(Some(PragmaArg::Bool(true)));
    let b_false = kind_is(&TokenKind::KwFalse).to(Some(PragmaArg::Bool(false)));
    let number = token_if("numberliteral", |t| matches!(t.kind, TokenKind::Number(_))).map_with(
        |tok, extra| {
            let src = super::tokens::state_ctx(extra.state()).src.clone();
            match &tok.kind {
                TokenKind::Number(span) => Some(PragmaArg::Number(span.text(&src).to_string())),
                _ => Some(PragmaArg::Ident(flex_ids::Symbol::empty())),
            }
        },
    );
    let string = token_if("stringliteral", |t| matches!(t.kind, TokenKind::Str(_))).map_with(
        |tok, extra| {
            let src = super::tokens::state_ctx(extra.state()).src.clone();
            match &tok.kind {
                TokenKind::Str(span) => Some(PragmaArg::Str(
                    crate::lexer::string::decode_string_escapes(span.text(&src)).into_owned(),
                )),
                _ => Some(PragmaArg::Ident(flex_ids::Symbol::empty())),
            }
        },
    );
    let ident = ident_tok().map(|tok| Some(PragmaArg::Ident(ident_text(&tok))));
    choice_bp![
        b_true.boxed(),
        b_false.boxed(),
        number.boxed(),
        string.boxed(),
        ident.boxed(),
        empty::<_, super::tokens::SpikeExtra>().to(None).boxed(),
    ]
}

/// One `use`-pragma item (`precision 34`).
pub(crate) fn pragma_item<'a>() -> BP<'a, PragmaItem> {
    ident_tok()
        .then(pragma_arg())
        .map(|(tok, arg)| PragmaItem {
            name: ident_text(&tok),
            arg,
        })
        .boxed()
}
