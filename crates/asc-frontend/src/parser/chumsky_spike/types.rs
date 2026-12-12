//! Spike type-expression and dotted-name parsers (mirrors the hand
//! parser's `ty.rs` subset: `*`, `void`, dotted names, `.<…>`
//! arguments, trailing `?` in annotation positions).

use super::error::SpikeError;
use super::tokens::{
    choice_dyn, expecting_message, ident_text, ident_tok, kind_is, peek_if, thru, tok_at, Ctx, BP,
};
use crate::ast::TypeExpression;
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// `true` for tokens that can close a type-argument list (the hand
/// parser's `expect_gt_close` set).
#[must_use]
fn is_gt_class(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Gt
            | TokenKind::Shr
            | TokenKind::ShrU
            | TokenKind::GtEq
            | TokenKind::ShrAssign
            | TokenKind::ShrUAssign
    )
}

/// Consume one `>` close from `tok`, pushing any remainder onto the
/// pending stack (mirrors `Parser::expect_gt_close` splitting:
/// `>>` → `>` + `>`, `>>>` → `>` + `>>`, `>=` → `>` + `=`,
/// `>>=` → `>` + `>=`, `>>>=` → `>` + `>>=`; the pending stack is
/// LIFO like the hand parser’s `inject`/`peek`).
fn split_gt_close(tok: Token, pending: &mut Vec<Token>) -> Token {
    let synth = |kind: TokenKind| Token {
        kind,
        span: tok.span,
        newline_before: false,
    };
    match &tok.kind {
        TokenKind::Shr => {
            pending.push(synth(TokenKind::Gt));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrU => {
            pending.push(synth(TokenKind::Gt));
            pending.push(synth(TokenKind::Gt));
            synth(TokenKind::Gt)
        }
        TokenKind::GtEq => {
            pending.push(synth(TokenKind::Assign));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrAssign => {
            pending.push(synth(TokenKind::GtEq));
            synth(TokenKind::Gt)
        }
        TokenKind::ShrUAssign => {
            pending.push(synth(TokenKind::ShrAssign));
            synth(TokenKind::Gt)
        }
        _ => tok,
    }
}

/// One `>` closing type arguments, with token splitting (mirrors
/// `Parser::expect_gt_close`): a multi-character token (`>>`,
/// `>>>`, `>=`, `>>=`, `>>>=`) closes one argument list and pushes
/// its remainder onto the pending stack, where the next close (or
/// the following `=`-expecting parser) picks it up. Insert-recovery
/// when no close is present matches the other closers.
pub(crate) fn gt_close<'a>(ctx: &Ctx) -> BP<'a, Token> {
    let lookup = ctx.clone();
    let pending = empty::<_, super::tokens::SpikeExtra>().try_map_with(move |(), extra| {
        let span = extra.span();
        let state: &mut Vec<Token> = &mut extra.state().0.pending;
        match state.last() {
            Some(front) if is_gt_class(&front.kind) => match state.pop() {
                Some(tok) => Ok(split_gt_close(tok, state)),
                None => Err(SpikeError::at(
                    span,
                    expecting_message("greaterthan", &TokenKind::Eof),
                )),
            },
            Some(front) => Err(SpikeError::at(
                span,
                expecting_message("greaterthan", &front.kind),
            )),
            None => Err(SpikeError::at(
                span,
                expecting_message("greaterthan", &TokenKind::Eof),
            )),
        }
    });
    let input = any::<_, super::tokens::SpikeExtra>().try_map_with(|tok: Token, extra| {
        let span = extra.span();
        if let Some(front) = extra.state().0.pending.last() {
            return Err(SpikeError::at(
                span,
                expecting_message("greaterthan", &front.kind),
            ));
        }
        if is_gt_class(&tok.kind) {
            let state: &mut Vec<Token> = &mut extra.state().0.pending;
            Ok(split_gt_close(tok, state))
        } else {
            Err(SpikeError::at(
                span,
                expecting_message("greaterthan", &tok.kind),
            ))
        }
    });
    let close = choice_dyn(vec![pending.boxed(), input.boxed()]);
    let lookup2 = lookup.clone();
    close
        .recover_with(chumsky::recovery::via_parser(
            empty::<_, super::tokens::SpikeExtra>().validate(move |(), extra, emit| {
                let idx = extra.span().end;
                let found = tok_at(&lookup2, idx);
                emit.emit(SpikeError::at(
                    extra.span(),
                    expecting_message("greaterthan", &found.kind),
                ));
                Token {
                    kind: TokenKind::Gt,
                    span: found.span,
                    newline_before: false,
                }
            }),
        ))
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
        recursive::<'a, 'a, &'a [Token], TypeExpression, super::tokens::SpikeExtra, _, _>(|ty| {
            let ty_b: BP<'a, TypeExpression> = super::tokens::guarded(ty.boxed());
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
            .or(empty::<_, super::tokens::SpikeExtra>().to(false))
            .boxed()
    } else {
        empty::<_, super::tokens::SpikeExtra>().to(false).boxed()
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

/// A type in a committed position (after `:`/`extends`): production
/// calls `parse_type_expression` unconditionally there, so a missing
/// type is its `expecting identifier before …` diagnostic at the
/// found token, not a silent swallow by a surrounding `or_not`.
/// Recovery fires only when the found token cannot start a type at
/// all (deeper failures keep the speculative error); it yields an
/// empty-base placeholder the caller can continue past.
pub(crate) fn committed_type<'a>(ctx: &Ctx) -> BP<'a, TypeExpression> {
    let lookup = ctx.clone();
    let dummy = peek_if("type", |t| {
        !matches!(
            t.kind,
            TokenKind::Ident(_) | TokenKind::Star | TokenKind::KwVoid
        )
    })
    .ignore_then(
        empty::<_, super::tokens::SpikeExtra>().validate(move |(), extra, emit| {
            let idx = extra.span().end;
            let found = tok_at(&lookup, idx).clone();
            emit.emit(SpikeError::at(
                extra.span(),
                expecting_message("identifier", &found.kind),
            ));
            TypeExpression {
                base: String::new(),
                args: Vec::new(),
                nullable: false,
                span: found.span,
            }
        }),
    );
    type_parser(ctx, true)
        .recover_with(chumsky::recovery::via_parser(dummy))
        .boxed()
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
