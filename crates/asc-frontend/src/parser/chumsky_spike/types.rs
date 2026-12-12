//! Spike type-expression and dotted-name parsers (mirrors the hand
//! parser's `ty.rs` subset: `*`, `void`, dotted names, `.<…>`
//! arguments, trailing `?` in annotation positions).

use super::error::SpikeError;
use super::tokens::{
    choice_dyn, expecting_message, ident_text, ident_tok, kind_is, thru, tok_at, token_if, Ctx, BP,
};
use crate::ast::TypeExpression;
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// One `>` closing type arguments. The hand parser splits a
/// multi-character token (`>>` → `>` + `>`, `>=` → `>` + `=`, …) via
/// injected pending tokens because its input is a mutable cursor.
/// A chumsky slice input is immutable, so the spike can only consume
/// the whole token as one close; nested closes (`Vector.<Vector.
/// <int>>`) therefore misparse and surface as insert-recovery errors
/// at the outer close. See `docs/workflow/chumsky-migration.md`.
pub(crate) fn gt_close<'a>(ctx: &Ctx) -> BP<'a, Token> {
    let lookup = ctx.clone();
    token_if("greaterthan", |t| {
        matches!(
            t.kind,
            TokenKind::Gt
                | TokenKind::Shr
                | TokenKind::ShrU
                | TokenKind::GtEq
                | TokenKind::ShrAssign
                | TokenKind::ShrUAssign
        )
    })
    .or_not()
    .validate(move |got, extra, emit| {
        if let Some(tok) = got {
            tok
        } else {
            let idx = extra.span().end;
            let found = tok_at(&lookup, idx).clone();
            emit.emit(SpikeError::at(
                extra.span(),
                expecting_message("greaterthan", &found.kind),
            ));
            Token {
                kind: TokenKind::Gt,
                span: found.span,
                newline_before: false,
            }
        }
    })
    .boxed()
}

/// One dotted-name segment after the first: `.name` or `.<args>`.
enum Segment {
    Name(String),
    Apply(Vec<TypeExpression>),
}

fn segment_parser<'a>(ctx: &Ctx, args_ty: BP<'a, TypeExpression>) -> BP<'a, Segment> {
    let dot_lt = kind_is(&TokenKind::Dot)
        .then_ignore(kind_is(&TokenKind::Lt))
        .ignore_then(type_args_with(ctx, args_ty))
        .map(Segment::Apply);
    let dot_ident = kind_is(&TokenKind::Dot)
        .ignore_then(ident_tok())
        .map(|tok| Segment::Name(ident_text(&tok)));
    choice_dyn(vec![dot_lt.boxed(), dot_ident.boxed()])
}

fn fold_segments(tok: &Token, segments: Vec<Segment>) -> (String, Vec<TypeExpression>) {
    let mut base = ident_text(tok);
    let mut args = Vec::new();
    for seg in segments {
        match seg {
            Segment::Name(name) => {
                base.push('.');
                base.push_str(&name);
            }
            Segment::Apply(a) => args = a,
        }
    }
    (base, args)
}

/// Type arguments after `.<` was consumed, over an existing type
/// parser handle: one or more types, then the `>` close
/// (insert-recovered).
fn type_args_with<'a>(ctx: &Ctx, ty: BP<'a, TypeExpression>) -> BP<'a, Vec<TypeExpression>> {
    let rest = kind_is(&TokenKind::Comma)
        .ignore_then(ty.clone())
        .repeated()
        .collect::<Vec<_>>();
    ty.then(rest)
        .then_ignore(gt_close(ctx))
        .map(|(head, tail)| {
            let mut all = vec![head];
            all.extend(tail);
            all
        })
        .boxed()
}

/// Type arguments after `.<` was consumed: one or more types, then
/// the `>` close (insert-recovered).
pub(crate) fn type_args<'a>(ctx: &Ctx) -> BP<'a, Vec<TypeExpression>> {
    type_args_with(ctx, type_parser(ctx, true))
}

/// A type in type position (mirrors `Parser::parse_type_expression`).
/// `allow_nullable` adds the trailing `?` annotation (never after
/// `as`/`is`/`instanceof`, where `?` starts a ternary).
///
/// The nullable grammar is knotted with `recursive` because type
/// arguments recurse (`Vector.<Vector.<int>>`): building it by
/// calling `type_parser` → `segment_parser` → `type_args` →
/// `type_parser` eagerly would loop forever at construction time.
/// The non-nullable variant reuses the nullable knot for its type
/// arguments (production likewise parses arguments with
/// `allow_nullable: true`) and differs only in the trailing `?`.
pub(crate) fn type_parser<'a>(ctx: &Ctx, allow_nullable: bool) -> BP<'a, TypeExpression> {
    if allow_nullable {
        recursive::<'a, 'a, &'a [Token], TypeExpression, extra::Err<SpikeError>, _, _>(|ty| {
            let ty_b: BP<'a, TypeExpression> = ty.boxed();
            type_body(ctx, true, ty_b)
        })
        .boxed()
    } else {
        let args_ty = type_parser(ctx, true);
        type_body(ctx, false, args_ty)
    }
}

fn type_body<'a>(
    ctx: &Ctx,
    allow_nullable: bool,
    args_ty: BP<'a, TypeExpression>,
) -> BP<'a, TypeExpression> {
    let star = kind_is(&TokenKind::Star).map_with({
        let ctx = ctx.clone();
        move |tok: Token, extra| TypeExpression {
            base: "*".to_string(),
            args: Vec::new(),
            nullable: false,
            span: thru(&ctx, tok.span, extra.span().end),
        }
    });
    let void = kind_is(&TokenKind::KwVoid).map_with({
        let ctx = ctx.clone();
        move |tok: Token, extra| TypeExpression {
            base: "void".to_string(),
            args: Vec::new(),
            nullable: false,
            span: thru(&ctx, tok.span, extra.span().end),
        }
    });
    let segments = segment_parser(ctx, args_ty).repeated().collect::<Vec<_>>();
    let question: BP<'a, bool> = if allow_nullable {
        kind_is(&TokenKind::Question)
            .to(true)
            .or(empty::<_, extra::Err<SpikeError>>().to(false))
            .boxed()
    } else {
        empty::<_, extra::Err<SpikeError>>().to(false).boxed()
    };
    let dotted = ident_tok().then(segments).then(question).map_with({
        let ctx = ctx.clone();
        move |((tok, segs), nullable): ((Token, Vec<Segment>), bool), extra| {
            let (base, args) = fold_segments(&tok, segs);
            TypeExpression {
                base,
                args,
                nullable,
                span: thru(&ctx, tok.span, extra.span().end),
            }
        }
    });
    choice_dyn(vec![star.boxed(), void.boxed(), dotted.boxed()])
}

/// Dotted name with optional `*` segments (mirrors
/// `Parser::parse_dotted_name_allow_star`): returns
/// `(path, last_dot_span, start_span)`.
pub(crate) fn dotted_name<'a>(ctx: &Ctx) -> BP<'a, (String, Option<Span>, Span)> {
    let first = kind_is(&TokenKind::Star)
        .to("*".to_string())
        .or(ident_tok().map(|tok| ident_text(&tok)));
    let segment = kind_is(&TokenKind::Dot).then(
        kind_is(&TokenKind::Star)
            .to("*".to_string())
            .or(ident_tok().map(|tok| ident_text(&tok))),
    );
    first
        .then(segment.repeated().collect::<Vec<_>>())
        .map_with({
            let ctx = ctx.clone();
            move |(head, segments): (String, Vec<(Token, String)>), extra| {
                let mut path = head;
                let mut last_dot = None;
                for (dot, seg) in &segments {
                    last_dot = Some(dot.span);
                    path.push('.');
                    path.push_str(seg);
                }
                let start = tok_at(&ctx, extra.span().start).span;
                (path, last_dot, start)
            }
        })
        .boxed()
}
