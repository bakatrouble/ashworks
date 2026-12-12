//! Spike declaration fragments shared by expressions and statements:
//! function heads (name/accessor/params/return type), parameters,
//! variable bindings, and pragma items. Mirrors the hand parser's
//! `decl.rs` subset (no attributes — see the migration doc).

use super::error::SpikeError;
use super::tokens::{
    choice_dyn, expect_insert, expecting_message, ident_text, ident_tok, kind_is, peek_if, tok_at,
    token_if, Ctx, BP,
};

use super::types::type_parser;
use crate::ast::{Expr, FunctionSig, Param, PragmaArg, PragmaItem, TypeExpression, VarBinding};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// `function` head after the keyword: optional `get`/`set`, optional
/// name, parameter list, optional return type.
pub(crate) struct FunctionHead {
    pub(crate) name: Option<String>,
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
    choice_dyn(vec![
        get.boxed(),
        set.boxed(),
        empty::<_, super::tokens::SpikeExtra>()
            .to((false, false))
            .boxed(),
    ])
}

fn head_name_parser<'a>() -> BP<'a, (Option<String>, Option<Span>)> {
    let ident = ident_tok().map(|tok| (Some(ident_text(&tok)), Some(tok.span)));
    let kw_name = token_if("identifier", |t| {
        matches!(t.kind, TokenKind::KwGet | TokenKind::KwSet)
    })
    .map(|tok| (Some(ident_text(&tok)), Some(tok.span)));
    choice_dyn(vec![
        ident.boxed(),
        kw_name.boxed(),
        empty::<_, super::tokens::SpikeExtra>()
            .to((None, None))
            .boxed(),
    ])
}

/// Parameter type after `:`: a type, or — for a reserved word (other
/// than `void`) — the production `… is not a valid type.` diagnostic
/// with the keyword consumed and no annotation.
fn param_type<'a>(ctx: &Ctx) -> BP<'a, Option<TypeExpression>> {
    let keyword_bad = token_if("type", |t| {
        t.kind.keyword_text().is_some() && !matches!(t.kind, TokenKind::KwVoid)
    })
    .validate(|tok: Token, extra, emit| {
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
    let good = type_parser(ctx, true).map(Some);
    choice_dyn(vec![keyword_bad.boxed(), good.boxed()])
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
    let default = kind_is(&TokenKind::Assign).ignore_then(expr).or_not();
    rest.then(ident_tok())
        .then(ty)
        .then(default)
        .map(|(((rest, name_tok), ty), default)| Param {
            name: ident_text(&name_tok),
            span: name_tok.span,
            ty,
            default,
            rest,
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
        .then_ignore(expect_insert(ctx, TokenKind::RParen));
    let return_type = kind_is(&TokenKind::Colon)
        .ignore_then(type_parser(ctx, true))
        .or_not();
    let assembled = accessor_parser()
        .then(head_name_parser())
        .then(paren_params)
        .then(return_type)
        .map(|parts| {
            let ((((getter, setter), (name, name_span)), params), return_type) = parts;
            FunctionHead {
                name,
                name_span,
                sig: FunctionSig {
                    params,
                    return_type,
                },
                getter,
                setter,
            }
        });
    if !decl {
        return assembled.boxed();
    }
    let lookup = ctx.clone();
    assembled
        .validate(move |head: FunctionHead, extra, emit| {
            if head.name.is_none() {
                let found = tok_at(&lookup, extra.span().start).clone();
                let mut span = extra.span();
                span.end = span.start;
                emit.emit(SpikeError::at(
                    span,
                    expecting_message("identifier", &found.kind),
                ));
            }
            head
        })
        .boxed()
}

/// One variable binding (`name[: Type][= init]`), no terminator.
pub(crate) fn var_binding<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, VarBinding> {
    let ty = kind_is(&TokenKind::Colon)
        .ignore_then(type_parser(ctx, true))
        .or_not();
    let init = kind_is(&TokenKind::Assign).ignore_then(expr).or_not();
    ident_tok()
        .then(ty)
        .then(init)
        .map(|((name_tok, ty), init)| VarBinding {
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
    let number =
        token_if("numberliteral", |t| matches!(t.kind, TokenKind::Number(_))).map(|tok| match tok
            .kind
        {
            TokenKind::Number(s) => Some(PragmaArg::Number(s)),
            _ => Some(PragmaArg::Ident(String::new())),
        });
    let string = token_if("stringliteral", |t| matches!(t.kind, TokenKind::Str(_))).map(|tok| {
        match tok.kind {
            TokenKind::Str(s) => Some(PragmaArg::Str(s)),
            _ => Some(PragmaArg::Ident(String::new())),
        }
    });
    let ident = ident_tok().map(|tok| Some(PragmaArg::Ident(ident_text(&tok))));
    choice_dyn(vec![
        b_true.boxed(),
        b_false.boxed(),
        number.boxed(),
        string.boxed(),
        ident.boxed(),
        empty::<_, super::tokens::SpikeExtra>().to(None).boxed(),
    ])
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
