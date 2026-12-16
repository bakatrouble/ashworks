//! Spike primary expressions (mirrors `parse_primary` and
//! `parse_new_or_primary`): literals, composites, leaf dispatch.

use super::decl::function_head;
use super::error::SpikeError;
use super::postfix::{apply_steps, args_parser, element_parser, postfix_step};
use super::stmt::block_body;
use super::tokens::{
    choice_bp, expect_insert, is_member_name, kind_is, member_name, peek_kind, peek_map, thru,
    token_if, Ctx, SpikeExtra, Tok, BP,
};
use super::types::type_args;
use crate::ast::{Expr, ExprKind, FunctionDef, ObjectKey, Qualified, TypeExpression};
use crate::lexer::{Span, Token, TokenKind, XmlMark, XmlSeg};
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
    choice_bp![computed.boxed(), named.boxed(),]
}

/// `@…` qualified tail (mirrors `parse_at_qualified`): additionally
/// accepts the `ns::name` / `ns::[expr]` forms where the qualifier is
/// a standalone identifier expression.
pub(crate) fn at_qualified_tail<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Qualified> {
    let ns_name = token_if("identifier", is_member_name).map_with({
        move |tok, extra| {
            Expr::new(
                ExprKind::Ident(member_text(&tok)),
                super::tokens::thru_extra(extra, tok.span),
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
    choice_bp![ns_form.boxed(), qualified_tail(ctx, self_expr, true),]
}

/// Convert a lexed `Xml` token payload to `ExprKind::Xml`, reusing the
/// handwritten parser's E4X snippet conversion for `{…}` embeddings
/// (their spans stay snippet-relative, as in production). This keeps the
/// snippet/missing-close diagnostics behaviour identical to the hand
/// parser without duplicating its recovery rules here.
fn xml_kind(
    segs: Vec<XmlSeg>,
    is_list: bool,
    no_match: Option<XmlMark>,
    ts: Span,
) -> Result<ExprKind, ParseError> {
    let eof = Token {
        kind: TokenKind::Eof,
        span: ts,
        newline_before: false,
    };
    let mut p = ProductionParser::new(vec![eof]);
    let xml = p.finish_xml_literal(ts, segs, is_list, no_match)?;
    Ok(xml.kind)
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
        TokenKind::Xml {
            segs,
            is_list,
            no_match,
        } => xml_kind(segs.clone(), *is_list, *no_match, tok.span)
            .map_err(|e| SpikeError::at(span, e.message)),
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
        other => {
            let _ = other;
            Err(SpikeError::expecting(span, "identifier"))
        }
    }
}

/// Leaf primaries: literals and identifier-like tokens in one
/// dispatch (mirrors `parse_primary`'s match arms and messages).
fn leaf_primary<'a>(_ctx: &Ctx) -> BP<'a, Expr> {
    super::tokens::any_tok()
        .try_map(|tok, span| {
            let start = tok.span;
            leaf_kind(&tok, span).map(|kind| (kind, start))
        })
        .map_with(|(kind, start): (ExprKind, crate::lexer::Span), extra| {
            Expr::new(kind, super::tokens::thru_extra(extra, start))
        })
        .boxed()
}

fn object_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    let key = super::tokens::any_tok().try_map(|tok, span| match &tok.kind {
        TokenKind::Ident(s) => Ok(ObjectKey::Ident(s.clone())),
        TokenKind::Str(s) => Ok(ObjectKey::Str(s.clone())),
        TokenKind::Number(s) => Ok(ObjectKey::Num(s.clone())),
        other => Err(SpikeError::at(
            SimpleSpan::from(span.end..span.end),
            format!("expected object key, found {other}"),
        )),
    });
    let field = key.then(expect_insert(ctx, TokenKind::Colon).ignore_then(self_expr.clone()));
    // Commit after `{`: a bad first key must fail the object
    // alternative with the key diagnostic (furthest-start merge
    // then prefers it over the leaf dispatch at `{`), not degrade
    // to an empty object with an insert-recovered `}` error.
    let fields = choice_bp![
        peek_kind(&TokenKind::RBrace)
            .ignore_then(empty::<_, super::tokens::SpikeExtra>().to(Vec::new()))
            .boxed(),
        super::tokens::separated1(field.clone().boxed(), field.boxed()),
    ];
    let trailing_comma = kind_is(&TokenKind::Comma)
        .then_ignore(peek_kind(&TokenKind::RBrace))
        .or_not()
        .ignored();
    let object = kind_is(&TokenKind::LBrace)
        .then(fields)
        .then_ignore(trailing_comma)
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map_with(|(tok, fields): (Tok<'_>, Vec<(ObjectKey, Expr)>), extra| {
            Expr::new(
                ExprKind::Object(fields),
                super::tokens::thru_extra(extra, tok.span),
            )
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
        .map_with(
            |((tok, head), (body, close_span)): (
                (Tok<'_>, super::decl::FunctionHead),
                (Vec<crate::ast::Stmt>, crate::lexer::Span),
            ),
             extra| {
                Expr::new(
                    ExprKind::Function(Box::new(FunctionDef {
                        attrs: Vec::new(),
                        metadata: Vec::new(),
                        name: head.name,
                        name_span: head.name_span,
                        sig: head.sig,
                        body: Some(body),
                        close_span: Some(close_span),
                        is_getter: head.getter,
                        is_setter: head.setter,
                        span: tok.span,
                    })),
                    super::tokens::thru_extra(extra, tok.span),
                )
            },
        );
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
        .map_with(|(tok, items): (Tok<'_>, Vec<Expr>), extra| {
            Expr::new(
                ExprKind::Paren(items),
                super::tokens::thru_extra(extra, tok.span),
            )
        });
    let array = kind_is(&TokenKind::LBracket)
        .then_ignore(empty::<_, SpikeExtra>().try_map_with(|(), extra| {
            extra.state().array_depth += 1;
            Ok(())
        }))
        .then(
            element_parser(ctx, self_expr.clone())
                .separated_by(kind_is(&TokenKind::Comma))
                .allow_trailing()
                .collect::<Vec<_>>(),
        )
        .then_ignore(super::decl::close_delimiter(
            TokenKind::RBracket,
            "rightbracket",
        ))
        .then_ignore(empty::<_, SpikeExtra>().try_map_with(|(), extra| {
            extra.state().array_depth -= 1;
            Ok(())
        }))
        .map_with(|(tok, items): (Tok<'_>, Vec<Expr>), extra| {
            Expr::new(
                ExprKind::Array(items),
                super::tokens::thru_extra(extra, tok.span),
            )
        });
    let object = object_parser(ctx, self_expr.clone());
    let function_expr = function_expr_parser(ctx, self_expr.clone(), stmt_b.clone());
    let at_primary = kind_is(&TokenKind::At)
        .ignore_then(at_qualified_tail(ctx, self_expr.clone()))
        .map_with(|qualified: Qualified, extra| {
            let span = extra.span();
            let ctx = super::tokens::state_ctx(extra.state());
            let start = super::tokens::tok_at(ctx, span.start).span;
            Expr::new(ExprKind::Qualified(qualified), thru(ctx, start, span.end))
        });
    let leaf = leaf_primary(ctx);
    custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        let which = peek_map(inp, |t| match t.kind {
            TokenKind::LParen => 1_u8,
            TokenKind::LBracket => 2,
            TokenKind::LBrace => 3,
            TokenKind::KwFunction => 4,
            TokenKind::At => 5,
            _ => 0,
        })
        .unwrap_or(0);
        match which {
            1 => inp.parse(paren.clone()),
            2 => inp.parse(array.clone()),
            3 => inp.parse(object.clone()),
            4 => inp.parse(function_expr.clone()),
            5 => inp.parse(at_primary.clone()),
            _ => inp.parse(leaf.clone()),
        }
    })
    .boxed()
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
        let primary_b = primary(ctx, self_expr.clone(), stmt_b.clone());
        let operand = custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
            let is_new = peek_map(inp, |t| matches!(t.kind, TokenKind::KwNew)).unwrap_or(false);
            if is_new {
                inp.parse(nop_b.clone())
            } else {
                inp.parse(primary_b.clone())
            }
        })
        .boxed();
        let operand = apply_steps(
            ctx,
            operand,
            postfix_step(ctx, self_expr.clone(), false),
            false,
        );
        let call_parser = kind_is(&TokenKind::LParen)
            .ignore_then(args_parser(ctx, self_expr.clone()))
            .then_ignore(expect_insert(ctx, TokenKind::RParen))
            .boxed();
        let call_tail = custom::<_, &[Token], Vec<Expr>, SpikeExtra>(move |inp| {
            let is_call = peek_map(inp, |t| matches!(t.kind, TokenKind::LParen)).unwrap_or(false);
            if is_call {
                inp.parse(call_parser.clone())
            } else {
                Ok(Vec::new())
            }
        })
        .boxed();
        let plain_new = operand.then(call_tail).map(|(callee, args)| ExprKind::New {
            callee: Box::new(callee),
            args,
        });
        let new_kind_parser = custom::<_, &[Token], ExprKind, SpikeExtra>(move |inp| {
            let is_vector = peek_map(inp, |t| matches!(t.kind, TokenKind::Lt)).unwrap_or(false);
            if is_vector {
                inp.parse(vector.clone())
            } else {
                inp.parse(plain_new.clone())
            }
        })
        .boxed();
        kind_is(&TokenKind::KwNew)
            .ignore_then(new_kind_parser)
            .map_with(|kind: ExprKind, extra| {
                let span = extra.span();
                let ctx = super::tokens::state_ctx(extra.state());
                let start = super::tokens::tok_at(ctx, span.start).span;
                Expr::new(kind, thru(ctx, start, span.end))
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
    let primary_b = primary(ctx, self_expr.clone(), stmt_b);
    let base = custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        let is_new = peek_map(inp, |t| matches!(t.kind, TokenKind::KwNew)).unwrap_or(false);
        if is_new {
            inp.parse(new_b.clone())
        } else {
            inp.parse(primary_b.clone())
        }
    })
    .boxed();
    apply_steps(ctx, base, postfix_step(ctx, self_expr, true), true)
}
