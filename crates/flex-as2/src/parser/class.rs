//! Class definitions: `class`/`dynamic class`/`intrinsic class`
//! bodies with member-attribute folding.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/class.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): upstream's imperative
//! member loop (attribute `HashMap` accumulated across
//! iterations) becomes a parsed step list folded at the end
//! (`fold_class_steps`) — duplicate/conflicting attributes and
//! trailing attributes are fold errors with the same diagnostic
//! class upstream's loop produced. Extensions: `intrinsic`
//! member attribute, body-less member functions.

use super::decl::{declaration, dot_separated_identifiers, function_signature};
use super::expr::separated1;
use super::recover::stmt_list;
use super::{BP, comma_sep, ident_is, kw, seps, tok};
use crate::ast::{ClassMember, ClassMemberAttribute, Expr, Function, Statement, StatementKind};
use crate::span::{Span, Spanned};
use crate::tokens::{Keyword, Token, TokenKind};
use chumsky::prelude::*;
use std::collections::HashMap;

/// Class-member function: signature plus optional body
/// (FLEX-324 extension for intrinsic stubs; upstream requires
/// the body).
pub(crate) fn class_function<'a>(stmt: BP<'a, Statement<'a>>) -> BP<'a, Spanned<Function<'a>>> {
    let body = tok(TokenKind::OpenBrace)
        .ignore_then(stmt_list(stmt, true))
        .then(tok(TokenKind::CloseBrace))
        .or_not();
    function_signature()
        .then(body)
        .map(|(signature, body)| {
            let (body_stmts, end) = match &body {
                Some((stmts, close)) => (stmts.clone(), close.span),
                None => (vec![], signature.span),
            };
            Spanned::new(
                Span::encompassing(signature.span, end),
                Function {
                    signature: signature.value,
                    body: body_stmts,
                },
            )
        })
        .boxed()
}

/// Class-body pieces: (name, extends, implements, members,
/// inner span) — factored alias for clippy `type_complexity`.
pub(crate) type ClassPieces<'a> = (
    Spanned<String>,
    Option<Spanned<String>>,
    Vec<Spanned<String>>,
    Vec<(
        Spanned<ClassMember<'a>>,
        HashMap<ClassMemberAttribute, Span>,
    )>,
    Span,
);

/// One class-body step (upstream loop arms).
enum ClassStep<'a> {
    Attr(ClassMemberAttribute, Span),
    Member(Box<Spanned<ClassMember<'a>>>),
}

/// Class body after the `class` keyword: name, extends,
/// implements, `{ members }`. Returns the pieces plus the inner
/// span (`name..close-brace`), mirroring upstream `class`
/// (the statement wrapper adds the keyword span).
pub(crate) fn class_body<'a>(
    stmt: BP<'a, Statement<'a>>,
    expr: BP<'a, Expr<'a>>,
) -> BP<'a, ClassPieces<'a>> {
    let extends = kw(Keyword::Extends)
        .ignore_then(dot_separated_identifiers())
        .or_not();
    let implements = kw(Keyword::Implements)
        .ignore_then(separated1(dot_separated_identifiers(), comma_sep()))
        .or_not()
        .map(Option::unwrap_or_default);
    let member_func = class_function(stmt.clone()).map(|f| {
        ClassStep::Member(Box::new(Spanned::new(
            f.span,
            ClassMember::Function(f.value),
        )))
    });
    let member_var = kw(Keyword::Var)
        .then(declaration(expr))
        .map(|(var_tok, decl)| {
            ClassStep::Member(Box::new(Spanned::new(
                Span::encompassing(var_tok.span, decl.span),
                ClassMember::Variable(decl.value),
            )))
        });
    let attr_static =
        kw(Keyword::Static).map(|t| ClassStep::Attr(ClassMemberAttribute::Static, t.span));
    let attr_public =
        kw(Keyword::Public).map(|t| ClassStep::Attr(ClassMemberAttribute::Public, t.span));
    let attr_private =
        kw(Keyword::Private).map(|t| ClassStep::Attr(ClassMemberAttribute::Private, t.span));
    let attr_intrinsic =
        ident_is("intrinsic").map(|t| ClassStep::Attr(ClassMemberAttribute::Intrinsic, t.span));
    let step = seps()
        .ignore_then(
            member_func
                .clone()
                .or(member_var)
                .or(attr_static)
                .or(attr_public)
                .or(attr_private)
                .or(attr_intrinsic),
        )
        .boxed();
    dot_separated_identifiers()
        .then(extends)
        .then(implements)
        .then_ignore(tok(TokenKind::OpenBrace))
        .then(step.repeated().collect::<Vec<_>>())
        .then_ignore(seps())
        .then(tok(TokenKind::CloseBrace))
        .try_map(|((((name, extends), implements), steps), close), span| {
            fold_class_steps(name, extends, implements, steps, close.span, span)
        })
        .boxed()
}

fn fold_class_steps(
    name: Spanned<String>,
    extends: Option<Spanned<String>>,
    implements: Vec<Spanned<String>>,
    steps: Vec<ClassStep<'_>>,
    close_span: Span,
    err_span: SimpleSpan,
) -> Result<ClassPieces<'_>, Rich<'_, Token<'_>, SimpleSpan>> {
    let inner_span = Span::encompassing(name.span, close_span);
    let mut members = vec![];
    let mut attributes: HashMap<ClassMemberAttribute, Span> = HashMap::new();
    for step in steps {
        match step {
            ClassStep::Attr(attr, span) => {
                let ok = match attr {
                    ClassMemberAttribute::Static | ClassMemberAttribute::Intrinsic => {
                        !attributes.contains_key(&attr)
                    }
                    ClassMemberAttribute::Public | ClassMemberAttribute::Private => {
                        !attributes.contains_key(&ClassMemberAttribute::Public)
                            && !attributes.contains_key(&ClassMemberAttribute::Private)
                    }
                };
                if !ok {
                    return Err(Rich::custom(
                        err_span,
                        "duplicate or conflicting class member attribute",
                    ));
                }
                attributes.insert(attr, span);
            }
            ClassStep::Member(member) => {
                members.push((*member, std::mem::take(&mut attributes)));
            }
        }
    }
    if !attributes.is_empty() {
        return Err(Rich::custom(
            err_span,
            "class member attribute without a member",
        ));
    }
    Ok((name, extends, implements, members, inner_span))
}

/// Wrap class-body pieces into a `Class`/`IntrinsicClass`
/// statement with the keyword span applied (upstream statement
/// dispatch: `Span::encompassing(start, result.span)`).
pub(crate) fn class_statement(
    kind_span: Span,
    intrinsic: bool,
    pieces: ClassPieces<'_>,
) -> Statement<'_> {
    let (name, extends, implements, members, inner_span) = pieces;
    let kind = if intrinsic {
        StatementKind::IntrinsicClass {
            name,
            extends,
            implements,
            members,
        }
    } else {
        StatementKind::Class {
            name,
            extends,
            implements,
            members,
        }
    };
    Statement::new(Span::encompassing(kind_span, inner_span), kind)
}
