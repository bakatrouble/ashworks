//! Spike primary expressions (mirrors `parse_primary` and
//! `parse_new_or_primary`): literals, composites, leaf dispatch.

use super::decl::function_head;
use super::error::SpikeError;
use super::postfix::{apply_steps, args_parser, element_parser, postfix_step};
use super::stmt::block_body;
use super::tokens::{
    choice_dyn, expect_insert, expecting_message, is_member_name, kind_is, member_name, peek_kind,
    thru, token_if, Ctx, BP,
};
use super::types::type_args;
use crate::ast::{Expr, ExprKind, FunctionDef, Qualified, TypeExpression, XmlPart};
use crate::lexer::{Token, TokenKind, XmlSeg};
use crate::parser::ParseError;
use crate::parser::Parser as ProductionParser;
use chumsky::prelude::*;

/// Text of a member-name token (mirrors `parse_member_name`).
pub(crate) fn member_text(tok: &Token) -> String {
    match &tok.kind {
        TokenKind::Ident(s) => s.clone(),
        TokenKind::Star => "*".to_string(),
        other => other.keyword_text().unwrap_or_default().to_string(),
    }
}

/// Qualified tail after `::` or `@`: `[expr]` or a member name.
/// The qualifier (if any) is filled in by the caller.
pub(crate) fn qualified_tail<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    is_attr: bool,
) -> BP<'a, Qualified> {
    let computed = kind_is(&TokenKind::LBracket)
        .ignore_then(self_expr.clone())
        .then_ignore(expect_insert(ctx, TokenKind::RBracket))
        .map(move |idx| Qualified {
            qualifier: None,
            name: None,
            computed: Some(Box::new(idx)),
            is_attr,
        });
    let named = member_name(ctx).map(move |name| Qualified {
        qualifier: None,
        name: Some(name),
        computed: None,
        is_attr,
    });
    choice_dyn(vec![computed.boxed(), named.boxed()])
}

/// `@…` qualified tail (mirrors `parse_at_qualified`): additionally
/// accepts the `ns::name` / `ns::[expr]` forms where the qualifier is
/// a standalone identifier expression.
pub(crate) fn at_qualified_tail<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Qualified> {
    let ctx_ns = ctx.clone();
    let ns_name = token_if("identifier", is_member_name).map_with({
        let ctx = ctx.clone();
        move |tok: Token, extra| {
            Expr::new(
                ExprKind::Ident(member_text(&tok)),
                thru(&ctx, tok.span, extra.span().end),
            )
        }
    });
    let ns_form = ns_name
        .then_ignore(peek_kind(&TokenKind::ColonColon))
        .then_ignore(kind_is(&TokenKind::ColonColon))
        .then(qualified_tail(ctx, self_expr.clone(), true))
        .map(|(qualifier, mut tail)| {
            tail.qualifier = Some(Box::new(qualifier));
            tail
        });
    let _ = ctx_ns;
    choice_dyn(vec![ns_form.boxed(), qualified_tail(ctx, self_expr, true)])
}

/// Convert a lexed `Xml` token payload to `ExprKind::Xml`, reusing
/// the hand parser's snippet expression parser for `{…}` embeddings
/// (their spans stay snippet-relative, as in production).
fn xml_kind(
    segs: Vec<XmlSeg>,
    is_list: bool,
    ts: crate::lexer::Span,
) -> Result<ExprKind, ParseError> {
    let mut parts = Vec::with_capacity(segs.len());
    for seg in segs {
        match seg {
            XmlSeg::Text(t) | XmlSeg::Raw(t) => parts.push(XmlPart::Text(t)),
            XmlSeg::Code(code) => {
                let mut e = ProductionParser::parse_snippet_expr(&code)?;
                e.span = ts;
                parts.push(XmlPart::Expr(Box::new(e)));
            }
        }
    }
    Ok(ExprKind::Xml { parts, is_list })
}

/// Leaf kind for one token (mirrors `parse_primary`'s match arms).
fn leaf_kind(tok: &Token, span: SimpleSpan<usize>) -> Result<ExprKind, SpikeError> {
    match &tok.kind {
        TokenKind::KwNull => Ok(ExprKind::Null),
        TokenKind::KwTrue => Ok(ExprKind::Bool(true)),
        TokenKind::KwFalse => Ok(ExprKind::Bool(false)),
        TokenKind::Number(s) => Ok(ExprKind::Number(s.clone())),
        TokenKind::Str(s) => Ok(ExprKind::Str(s.clone())),
        TokenKind::Regex { pattern, flags } => Ok(ExprKind::Regex {
            pattern: pattern.clone(),
            flags: flags.clone(),
        }),
        TokenKind::Xml { segs, is_list } => {
            xml_kind(segs.clone(), *is_list, tok.span).map_err(|e| SpikeError::at(span, e.message))
        }
        TokenKind::Ident(s) => Ok(ExprKind::Ident(s.clone())),
        TokenKind::KwPublic | TokenKind::KwPrivate | TokenKind::KwProtected => {
            Ok(ExprKind::Ident(member_text(tok)))
        }
        TokenKind::KwThis => Ok(ExprKind::This),
        TokenKind::KwSuper => Ok(ExprKind::Super),
        TokenKind::Lt | TokenKind::KwCatch | TokenKind::KwFinally | TokenKind::KwElse => {
            Err(SpikeError::at(
                span,
                format!(
                    "Syntax error: {} is unexpected.",
                    tok.kind.reference_found()
                ),
            ))
        }
        other => Err(SpikeError::at(span, expecting_message("identifier", other))),
    }
}

/// Leaf primaries: literals and identifier-like tokens in one
/// dispatch (mirrors `parse_primary`'s match arms and messages).
fn leaf_primary<'a>(ctx: &Ctx) -> BP<'a, Expr> {
    any::<_, super::tokens::SpikeExtra>()
        .try_map(|tok: Token, span| {
            let start = tok.span;
            leaf_kind(&tok, span).map(|kind| (kind, start))
        })
        .map_with({
            let ctx = ctx.clone();
            move |(kind, start): (ExprKind, crate::lexer::Span), extra| {
                Expr::new(kind, thru(&ctx, start, extra.span().end))
            }
        })
        .boxed()
}

fn object_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    let key = any::<_, super::tokens::SpikeExtra>().try_map(|tok: Token, span| match &tok.kind {
        TokenKind::Ident(s) | TokenKind::Str(s) | TokenKind::Number(s) => Ok(s.clone()),
        other => Err(SpikeError::at(
            SimpleSpan {
                start: span.end,
                end: span.end,
                context: (),
            },
            format!("expected object key, found {other}"),
        )),
    });
    let field = key.then(expect_insert(ctx, TokenKind::Colon).ignore_then(self_expr.clone()));
    // Commit after `{`: a bad first key must fail the object
    // alternative with the key diagnostic (furthest-start merge
    // then prefers it over the leaf dispatch at `{`), not degrade
    // to an empty object with an insert-recovered `}` error.
    let fields = choice_dyn(vec![
        peek_kind(&TokenKind::RBrace)
            .ignore_then(empty::<_, super::tokens::SpikeExtra>().to(Vec::new()))
            .boxed(),
        super::tokens::separated1(field.clone().boxed(), field.boxed()),
    ]);
    let trailing_comma = kind_is(&TokenKind::Comma)
        .then_ignore(peek_kind(&TokenKind::RBrace))
        .or_not()
        .ignored();
    let object = kind_is(&TokenKind::LBrace)
        .then(fields)
        .then_ignore(trailing_comma)
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map_with({
            let ctx = ctx.clone();
            move |(tok, fields): (Token, Vec<(String, Expr)>), extra| {
                Expr::new(
                    ExprKind::Object(fields),
                    thru(&ctx, tok.span, extra.span().end),
                )
            }
        });
    object.boxed()
}

fn function_expr_parser<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let function_expr = kind_is(&TokenKind::KwFunction)
        .then(function_head(ctx, self_expr.clone(), false))
        .then(
            super::postfix::push_block(crate::parser::program::BlockKind::Function)
                .ignore_then(block_body(ctx, stmt_b.clone())),
        )
        .then_ignore(super::postfix::pop_block())
        .map_with({
            let ctx = ctx.clone();
            move |((tok, head), (body, close_span)): (
                (Token, super::decl::FunctionHead),
                (Vec<crate::ast::Stmt>, crate::lexer::Span),
            ),
                  extra| {
                Expr::new(
                    ExprKind::Function(Box::new(FunctionDef {
                        attrs: Vec::new(),
                        name: head.name,
                        name_span: head.name_span,
                        sig: head.sig,
                        body: Some(body),
                        close_span: Some(close_span),
                        is_getter: head.getter,
                        is_setter: head.setter,
                        span: tok.span,
                    })),
                    thru(&ctx, tok.span, extra.span().end),
                )
            }
        });
    function_expr.boxed()
}

/// Composite primaries plus the leaf dispatch (mirrors
/// `parse_primary`): `(…)`, `[…]`, `{…}`, `function…`, `@…`, leaves.
fn primary<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let paren = kind_is(&TokenKind::LParen)
        .then(
            self_expr
                .clone()
                .separated_by(kind_is(&TokenKind::Comma))
                .allow_trailing()
                .collect::<Vec<_>>(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .map_with({
            let ctx = ctx.clone();
            move |(tok, items): (Token, Vec<Expr>), extra| {
                Expr::new(
                    ExprKind::Paren(items),
                    thru(&ctx, tok.span, extra.span().end),
                )
            }
        });
    let array = kind_is(&TokenKind::LBracket)
        .then(
            element_parser(ctx, self_expr.clone())
                .separated_by(kind_is(&TokenKind::Comma))
                .allow_trailing()
                .collect::<Vec<_>>(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RBracket))
        .map_with({
            let ctx = ctx.clone();
            move |(tok, items): (Token, Vec<Expr>), extra| {
                Expr::new(
                    ExprKind::Array(items),
                    thru(&ctx, tok.span, extra.span().end),
                )
            }
        });
    let object = object_parser(ctx, self_expr.clone());
    let function_expr = function_expr_parser(ctx, self_expr.clone(), stmt_b.clone());
    let at_primary = kind_is(&TokenKind::At)
        .ignore_then(at_qualified_tail(ctx, self_expr.clone()))
        .map_with({
            let ctx = ctx.clone();
            move |qualified: Qualified, extra| {
                let start = super::tokens::tok_at(&ctx, extra.span().start).span;
                Expr::new(
                    ExprKind::Qualified(qualified),
                    thru(&ctx, start, extra.span().end),
                )
            }
        });
    choice_dyn(vec![
        paren.boxed(),
        array.boxed(),
        object.boxed(),
        function_expr.boxed(),
        at_primary.boxed(),
        leaf_primary(ctx),
    ])
}

/// `new …` (mirrors `parse_new_or_primary`): vector literals,
/// `new new C()`, and the operand/call split where `(…)` belongs
/// to `new` unless a member step intervenes first.
fn new_or_primary<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|nop| {
        let nop_b: BP<'a, Expr> = super::tokens::guarded(nop.boxed());
        let vector = kind_is(&TokenKind::Lt)
            .ignore_then(type_args(ctx))
            .then_ignore(kind_is(&TokenKind::LBracket))
            .then(
                element_parser(ctx, self_expr.clone())
                    .separated_by(kind_is(&TokenKind::Comma))
                    .allow_trailing()
                    .collect::<Vec<_>>(),
            )
            .then_ignore(expect_insert(ctx, TokenKind::RBracket))
            .map(|(mut tys, items)| {
                let ty = if tys.len() == 1 {
                    tys.pop().unwrap_or_else(|| {
                        TypeExpression::simple(String::new(), crate::lexer::Span::default())
                    })
                } else {
                    let joined = tys
                        .iter()
                        .map(TypeExpression::qualified)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let span = tys.first().map_or_else(Default::default, |t| t.span);
                    TypeExpression {
                        base: joined,
                        args: Vec::new(),
                        nullable: false,
                        span,
                    }
                };
                ExprKind::Vector { ty, items }
            });
        let operand = choice_dyn(vec![
            nop_b.clone(),
            primary(ctx, self_expr.clone(), stmt_b.clone()),
        ]);
        let operand = apply_steps(ctx, operand, postfix_step(ctx, self_expr.clone(), false));
        let call_tail = kind_is(&TokenKind::LParen)
            .ignore_then(args_parser(ctx, self_expr.clone()))
            .then_ignore(expect_insert(ctx, TokenKind::RParen))
            .or_not();
        let plain_new = operand.then(call_tail).map(|(callee, args)| ExprKind::New {
            callee: Box::new(callee),
            args: args.unwrap_or_default(),
        });
        kind_is(&TokenKind::KwNew)
            .ignore_then(choice_dyn(vec![vector.boxed(), plain_new.boxed()]))
            .map_with({
                let ctx = ctx.clone();
                move |kind: ExprKind, extra| {
                    let start = super::tokens::tok_at(&ctx, extra.span().start).span;
                    Expr::new(kind, thru(&ctx, start, extra.span().end))
                }
            })
    })
    .boxed()
}

/// Postfix atom: `new`/primary followed by the full postfix chain.
pub(crate) fn atom_parser<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let new_b = new_or_primary(ctx, self_expr.clone(), stmt_b.clone());
    let base = choice_dyn(vec![new_b, primary(ctx, self_expr.clone(), stmt_b.clone())]);
    apply_steps(ctx, base, postfix_step(ctx, self_expr, true))
}
