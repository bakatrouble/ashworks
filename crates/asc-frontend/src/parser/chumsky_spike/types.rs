//! Spike type-expression and dotted-name parsers (mirrors the hand
//! parser's `ty.rs` subset: `*`, `void`, dotted names, `.<…>`
//! arguments, trailing `?` in annotation positions).

use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, emit_now, gt_close, ident_text, ident_tok,
    kind_is, peek_if, peek_map, skip_to_match, state_ctx, take_next, tok_at,
};
use crate::ast::TypeExpression;
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// One segment after the first name: `.name`, `.<args>`, `::name`.
/// Indices are token positions for cast-outcome diagnostics.
enum Segment {
    Name(String),
    Apply(Vec<TypeExpression>),
    QualifiedName(String, usize),
    QualifiedStar(usize),
    QualifiedBracket,
}

/// Qualified-tail tracking for cast/annotation diagnostics.
struct QualifiedTail {
    tail: String,
    ns: String,
    name: String,
    name_idx: usize,
    star_idx: Option<usize>,
    bracket: bool,
    applied: bool,
}

fn segment_parser<'a>(ctx: &Ctx, args_ty: BP<'a, TypeExpression>) -> BP<'a, Segment> {
    // Type-argument depth: cast-mode Access outcomes are
    // suppressed inside `.<…>` (`as Vector.<CONFIG::N>` accepts);
    // the committed dot_lt custom below maintains it.
    // Committed `.<`: production checks Dot+Lt lookahead, then parses
    // the argument list unconditionally (`parse_type_args`), so a bad
    // argument type reports its own diagnostic instead of unwinding
    // the whole templatized suffix.
    let args_p = type_args_with(ctx, args_ty.clone());
    let dot_lt = custom::<_, &[Token], Segment, SpikeExtra>(move |inp| {
        let idx = cursor_index(inp);
        if inp.state().pending.last().is_some() {
            return Err(SpikeError::expecting(SimpleSpan::from(idx..idx), "dot"));
        }
        let ctxs = state_ctx(inp.state()).clone();
        if !matches!(tok_at(&ctxs, idx).kind, TokenKind::Dot)
            || !matches!(tok_at(&ctxs, idx + 1).kind, TokenKind::Lt)
        {
            return Err(SpikeError::expecting(SimpleSpan::from(idx..idx), "dot"));
        }
        take_next(inp);
        take_next(inp);
        inp.state().type_arg_depth += 1;
        let args = inp.parse(args_p.clone())?;
        inp.state().type_arg_depth = inp.state().type_arg_depth.saturating_sub(1);
        Ok(Segment::Apply(args))
    })
    .boxed();
    let dot_ident = kind_is(&TokenKind::Dot)
        .ignore_then(ident_tok())
        .map(|tok| Segment::Name(ident_text(&tok)));
    let qualified_bracket = kind_is(&TokenKind::ColonColon)
        .then_ignore(kind_is(&TokenKind::LBracket))
        .ignore_then(args_ty.clone())
        .then_ignore(kind_is(&TokenKind::RBracket))
        .map(|_| Segment::QualifiedBracket);
    let qualified_name = kind_is(&TokenKind::ColonColon)
        .ignore_then(ident_tok())
        .map_with(|tok, extra| Segment::QualifiedName(ident_text(&tok), extra.span().start + 1));
    let qualified_star = kind_is(&TokenKind::ColonColon)
        .then_ignore(kind_is(&TokenKind::Star))
        .map_with(|_tok, extra| Segment::QualifiedStar(extra.span().start + 1));
    choice_bp![
        dot_lt.boxed(),
        dot_ident.boxed(),
        qualified_bracket.boxed(),
        qualified_name.boxed(),
        qualified_star.boxed(),
    ]
}

/// Folds segments into `(base, args, qualified)`; the tail is the
/// trailing dotted segment after `::` (empty if bare). Cast-mode
/// Access outcomes (mirrors hand `cast_access_outcome`): bracket
/// and non-config tails report the qualifier, star reports `*`,
/// config tails report the name unless defined (consts defer to
/// semantics coercion, reference-like defines stay silent).
fn cast_access(
    tail: &QualifiedTail,
    first_name: &str,
    first_idx: usize,
    state: &super::tokens::SpikeState,
) -> Option<(usize, String)> {
    if tail.bracket {
        return Some((
            first_idx,
            format!("Access of undefined property {first_name}."),
        ));
    }
    if let Some(idx) = tail.star_idx {
        return Some((idx, "Access of undefined property *.".to_string()));
    }
    if super::config_stmt::is_config_ns(state, &tail.ns) {
        let key = (tail.ns.clone(), tail.name.clone());
        if state.defines.consts.contains_key(&key) || state.defines.splices.contains_key(&key) {
            None
        } else {
            Some((
                tail.name_idx,
                format!("Access of undefined property {}.", tail.name),
            ))
        }
    } else {
        Some((
            first_idx,
            format!("Access of undefined property {first_name}."),
        ))
    }
}

fn fold_segments(
    tok: &Token,
    segments: Vec<Segment>,
) -> (String, Vec<TypeExpression>, Option<QualifiedTail>) {
    let mut base = ident_text(tok);
    let mut last_seg = base.clone();
    let mut args = Vec::new();
    let mut qualified: Option<QualifiedTail> = None;
    for seg in segments {
        match seg {
            Segment::Name(name) => {
                base.push('.');
                if let Some(q) = &mut qualified {
                    q.tail.clone_from(&name);
                } else {
                    last_seg.clone_from(&name);
                }
                base.push_str(&name);
            }
            Segment::Apply(a) => {
                if let Some(q) = &mut qualified {
                    q.applied = true;
                }
                args = a;
            }
            Segment::QualifiedName(name, idx) => {
                base.push_str("::");
                base.push_str(&name);
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: name.clone(),
                    name_idx: idx,
                    star_idx: None,
                    bracket: false,
                    applied: false,
                });
                last_seg = name;
            }
            Segment::QualifiedStar(idx) => {
                base.push_str("::*");
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: String::new(),
                    name_idx: idx,
                    star_idx: Some(idx),
                    bracket: false,
                    applied: false,
                });
            }
            Segment::QualifiedBracket => {
                base.push_str("::[]");
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: String::new(),
                    name_idx: 0,
                    star_idx: None,
                    bracket: true,
                    applied: false,
                });
            }
        }
    }
    (base, args, qualified)
}

/// Type arguments after `.<` was consumed, over an existing type
/// parser handle: one or more types, then the `>` close. A missing
/// argument type takes the `expect_ident` recovery (diagnostic at
/// the current token, skip to an identifier adopting its text), and
/// the close takes `missing_gt_close` skip recovery — mirroring
/// `parse_type_args` + `expect_gt_close` in recovery mode.
fn type_args_with<'a>(ctx: &Ctx, ty: BP<'a, TypeExpression>) -> BP<'a, Vec<TypeExpression>> {
    let gt = gt_close(ctx);
    custom::<_, &[Token], Vec<TypeExpression>, SpikeExtra>(move |inp| {
        let mut args = Vec::new();
        loop {
            let start_idx = cursor_index(inp);
            let arg = match inp.parse(ty.clone()) {
                Ok(a) => a,
                Err(e) => {
                    emit_now(inp, e);
                    let adopted = skip_to_match(inp, &TokenKind::Ident(String::new()));
                    let base = adopted.map_or_else(String::new, |tok| ident_text(&tok));
                    let span = tok_at(state_ctx(inp.state()), start_idx).span;
                    TypeExpression {
                        base,
                        args: Vec::new(),
                        nullable: false,
                        span,
                    }
                }
            };
            args.push(arg);
            if peek_map(inp, |t| matches!(t.kind, TokenKind::Comma)).unwrap_or(false) {
                take_next(inp);
                continue;
            }
            break;
        }
        inp.parse(gt.clone())?;
        Ok(args)
    })
    .boxed()
}

/// Type arguments after `.<` was consumed in expression position
/// (cast-mode arguments, mirroring the hand apply-type path).
pub(crate) fn type_args<'a>(ctx: &Ctx) -> BP<'a, Vec<TypeExpression>> {
    type_args_with(ctx, type_parser(ctx, false))
}

/// A type in type position (mirrors `Parser::parse_type_expression`).
/// `allow_nullable` adds the trailing `?` annotation (never after
/// `as`/`is`/`instanceof`, where `?` starts a ternary) and selects
/// annotation vs cast qualified-tail diagnostics. The grammar is
/// knotted with `recursive` because type arguments recurse
/// (`Vector.<Vector.<int>>`); the mode propagates into arguments.
pub(crate) fn type_parser<'a>(ctx: &Ctx, allow_nullable: bool) -> BP<'a, TypeExpression> {
    let parser =
        recursive::<'a, 'a, &'a [Token], TypeExpression, super::tokens::SpikeExtra, _, _>(|ty| {
            let ty_b: BP<'a, TypeExpression> = super::tokens::guarded(ty.boxed());
            type_body(ctx, allow_nullable, ty_b)
        })
        .boxed();
    if allow_nullable {
        super::tokens::guarded(parser)
    } else {
        parser
    }
}

fn type_body<'a>(
    ctx: &Ctx,
    allow_nullable: bool,
    args_ty: BP<'a, TypeExpression>,
) -> BP<'a, TypeExpression> {
    let star = kind_is(&TokenKind::Star).map_with(|tok, extra| TypeExpression {
        base: "*".to_string(),
        args: Vec::new(),
        nullable: false,
        span: super::tokens::thru_extra(extra, tok.span),
    });
    let void = kind_is(&TokenKind::KwVoid).map_with(|tok, extra| TypeExpression {
        base: "void".to_string(),
        args: Vec::new(),
        nullable: false,
        span: super::tokens::thru_extra(extra, tok.span),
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
    let dotted = ident_tok().then(segments).then(question).map_with(
        move |((tok, segs), nullable): ((super::tokens::Tok<'_>, Vec<Segment>), bool), extra| {
            let first_name = ident_text(&tok);
            let first_idx = extra.span().start;
            let (base, args, qualified) = fold_segments(&tok, segs);
            if allow_nullable {
                // Qualified types report `kError_UnknownType` at the
                // last name token in annotation positions.
                if let Some(q) = &qualified {
                    let span = extra.span();
                    let last_idx = span.end.saturating_sub(1 + usize::from(nullable));
                    extra.state().config_errors.push(SpikeError::at(
                        SimpleSpan::from(last_idx..last_idx),
                        format!(
                            "Type was not found or was not a compile-time constant: {}.",
                            q.tail
                        ),
                    ));
                }
            } else if let Some(q) = &qualified
                && !q.applied
                && extra.state().type_arg_depth == 0
                && let Some((idx, message)) = cast_access(q, &first_name, first_idx, extra.state())
            {
                extra
                    .state()
                    .config_errors
                    .push(SpikeError::at(SimpleSpan::from(idx..idx), message));
            }
            TypeExpression {
                base,
                args,
                nullable,
                span: super::tokens::thru_extra(extra, tok.span),
            }
        },
    );
    choice_bp![star.boxed(), void.boxed(), dotted.boxed(),]
}

/// A type in a committed position (after `:`/`extends`): production
/// calls `parse_type_expression` unconditionally there, so a missing
/// type is its `expecting identifier before …` diagnostic at the
/// found token, not a silent swallow by a surrounding `or_not`.
pub(crate) fn committed_type<'a>(ctx: &Ctx) -> BP<'a, TypeExpression> {
    let dummy = peek_if("type", |t| {
        !matches!(
            t.kind,
            TokenKind::Ident(_) | TokenKind::Star | TokenKind::KwVoid
        )
    })
    .ignore_then(
        empty::<_, super::tokens::SpikeExtra>().validate(move |(), extra, emit| {
            let idx = extra.span().end;
            let found = tok_at(super::tokens::state_ctx(extra.state()), idx).clone();
            emit.emit(SpikeError::expecting(extra.span(), "identifier"));
            TypeExpression {
                base: String::new(),
                args: Vec::new(),
                nullable: false,
                span: found.span,
            }
        }),
    );
    let parser = type_parser(ctx, true)
        .recover_with(chumsky::recovery::via_parser(dummy))
        .boxed();
    custom::<_, &[Token], (TypeExpression, Option<usize>), super::tokens::SpikeExtra>(move |inp| {
        let start = super::tokens::cursor_index(inp);
        let trips = inp.state().depth_trips;
        let result = inp.parse(parser.clone());
        if inp.state().depth_trips == trips {
            return result.map(|ty| (ty, None));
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
            TypeExpression {
                base: String::new(),
                args: Vec::new(),
                nullable: false,
                span,
            },
            Some(depth_at),
        ))
    })
    .validate(|(ty, depth), _, emit| {
        if let Some(idx) = depth {
            emit.emit(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Syntax error: input nested too deeply.".to_string(),
            ));
        }
        ty
    })
    .boxed()
}

/// Dotted name with optional `*` segments (mirrors
/// `Parser::parse_dotted_name_allow_star`): returns
/// `(path, last_dot_span, start_span)`.
pub(crate) fn dotted_name<'a>(_ctx: &Ctx) -> BP<'a, (String, Option<Span>, Span)> {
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
        .map_with(
            |(head, segments): (String, Vec<(super::tokens::Tok<'_>, String)>), extra| {
                let start_idx = extra.span().start;
                let ctx = super::tokens::state_ctx(extra.state());
                let mut path = head;
                let mut last_dot = None;
                for (dot, seg) in &segments {
                    last_dot = Some(dot.span);
                    path.push('.');
                    path.push_str(seg);
                }
                let start = tok_at(ctx, start_idx).span;
                (path, last_dot, start)
            },
        )
        .boxed()
}
