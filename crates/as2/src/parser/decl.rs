//! Declarations: variables, function signatures, classes,
//! interfaces, imports.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/statement.rs` declaration /
//! function / interface / import productions and
//! `.../parser/class.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: chumsky translation;
//! class-member attribute handling folds a parsed step list
//! (upstream imperative loop state); extensions: `intrinsic`
//! member attribute and body-less functions in class/interface
//! bodies (upstream requires a body; every upstream sample has
//! one, so oracle parity is unaffected).

use super::expr::{separated0, separated1, type_name};
use super::recover::stmt_list;
use super::{BP, comma_sep, ident_tok, kw, seps, tok};
use crate::ast::{
    Declaration, Expr, Function, FunctionArgument, FunctionSignature, FunctionType, Import,
    Statement,
};
use crate::span::{Span, Spanned};
use crate::tokens::{Keyword, Operator, TokenKind};
use chumsky::prelude::*;

/// `declaration` (upstream): `name [: Type] [= expr]`.
/// The with-initializer alternative is tried first (it requires
/// the `=`), mirroring upstream's `cut_err(opt(Assign))` commit.
pub(crate) fn declaration(expr: BP<'_, Expr>) -> BP<'_, Spanned<Declaration>> {
    let with_value = ident_tok()
        .then(type_name().or_not())
        .then_ignore(tok(TokenKind::Operator(Operator::Assign)))
        .then(expr.clone())
        .map(|((name, type_name), value)| {
            let end = value.span;
            Spanned::new(
                Span::encompassing(name.span, end),
                Declaration {
                    name: Spanned::new(name.span, name.raw.to_owned()),
                    value: Some(value),
                    type_name,
                },
            )
        })
        .boxed();
    let no_value = ident_tok()
        .then(type_name().or_not())
        .map(|(name, type_name)| {
            let end = type_name.as_ref().map_or(name.span, |t| t.span);
            Spanned::new(
                Span::encompassing(name.span, end),
                Declaration {
                    name: Spanned::new(name.span, name.raw.to_owned()),
                    value: None,
                    type_name,
                },
            )
        })
        .boxed();
    with_value.or(no_value).boxed()
}

/// `declaration_list` (upstream `separated(0.., declaration, Comma)`).
pub(crate) fn declaration_list(expr: BP<'_, Expr>) -> BP<'_, Vec<Spanned<Declaration>>> {
    separated0(declaration(expr), comma_sep())
}

/// `function_signature` (upstream): `function [get|set] [name]
/// (args) [: Type]`.
pub(crate) fn function_signature<'a>() -> BP<'a, Spanned<FunctionSignature>> {
    let start = kw(Keyword::Function);
    let function_type = kw(Keyword::Get)
        .map(|_| FunctionType::Getter)
        .or(kw(Keyword::Set).map(|_| FunctionType::Setter))
        .or_not()
        .map(|o| o.unwrap_or(FunctionType::Regular));
    let name = ident_tok()
        .map(|t| Spanned::new(t.span, t.raw.to_owned()))
        .or_not();
    let args = separated0(
        ident_tok()
            .then(type_name().or_not())
            .map(|(name, type_name)| FunctionArgument {
                name: name.raw.to_owned(),
                type_name,
            })
            .boxed(),
        comma_sep(),
    );
    start
        .then(function_type)
        .then(name)
        .then_ignore(tok(TokenKind::OpenParen))
        .then(args)
        .then(tok(TokenKind::CloseParen))
        .then(type_name().or_not())
        .map(
            |(((((start, function_type), name), args), paren_end), return_type)| {
                let end = return_type.as_ref().map_or(paren_end.span, |t| t.span);
                Spanned::new(
                    Span::encompassing(start.span, end),
                    FunctionSignature {
                        name,
                        args,
                        return_type,
                        function_type,
                    },
                )
            },
        )
        .boxed()
}

/// `function` with a required body (upstream `function`): used
/// for expression literals.
pub(crate) fn function_parser(stmt: BP<'_, Statement>) -> BP<'_, Spanned<Function>> {
    function_signature()
        .then(tok(TokenKind::OpenBrace))
        .then(stmt_list(stmt, true))
        .then(tok(TokenKind::CloseBrace))
        .map(|(((signature, _open), body), close)| {
            Spanned::new(
                Span::encompassing(signature.span, close.span),
                Function {
                    signature: signature.value,
                    body,
                },
            )
        })
        .boxed()
}

/// `dot_separated_identifiers` (upstream): `a.b.C` → joined name.
pub(crate) fn dot_separated_identifiers<'a>() -> BP<'a, Spanned<String>> {
    separated1(
        ident_tok()
            .map(|t| Spanned::new(t.span, t.raw.to_owned()))
            .boxed(),
        tok(TokenKind::Period)
            .ignore_then(empty::<_, crate::parser::Extra<'_>>())
            .boxed(),
    )
    .map(|path| {
        let span = Span::encompassing(
            path.first().map_or(Span::default(), |s| s.span),
            path.last().map_or(Span::default(), |s| s.span),
        );
        let name = path
            .iter()
            .map(|s| s.value.as_str())
            .collect::<Vec<_>>()
            .join(".");
        Spanned::new(span, name)
    })
    .boxed()
}

/// `import` production (upstream): dotted path, last segment is
/// the imported name.
pub(crate) fn import_parser<'a>() -> BP<'a, Spanned<Import>> {
    separated1(
        ident_tok()
            .map(|t| Spanned::new(t.span, t.raw.to_owned()))
            .boxed(),
        tok(TokenKind::Period)
            .ignore_then(empty::<_, crate::parser::Extra<'_>>())
            .boxed(),
    )
    .map(|path| {
        let start = path.first().map_or(Span::default(), |s| s.span);
        let end = path.last().map_or(Span::default(), |s| s.span);
        let mut segments: Vec<String> = path.into_iter().map(|p| p.value).collect();
        let name = segments.pop().unwrap_or_default();
        Spanned::new(
            Span::encompassing(start, end),
            Import {
                path: segments,
                name,
            },
        )
    })
    .boxed()
}

/// Interface-body pieces: (name, extends, signatures, inner span).
pub(crate) type InterfacePieces = (
    Spanned<String>,
    Option<Spanned<String>>,
    Vec<Spanned<FunctionSignature>>,
    Span,
);

/// Interface body after the `interface` keyword (upstream
/// `interface`): name, optional single extends, `{ signatures }`.
pub(crate) fn interface_definition<'a>() -> BP<'a, InterfacePieces> {
    let extends = kw(Keyword::Extends)
        .ignore_then(dot_separated_identifiers())
        .or_not();
    let sig = seps().ignore_then(function_signature()).boxed();
    dot_separated_identifiers()
        .then(extends)
        .then_ignore(tok(TokenKind::OpenBrace))
        .then(sig.repeated().collect::<Vec<_>>())
        .then_ignore(seps())
        .then(tok(TokenKind::CloseBrace))
        .map(|(((name, extends), body), close)| {
            let span = Span::encompassing(name.span, close.span);
            (name, extends, body, span)
        })
        .boxed()
}
