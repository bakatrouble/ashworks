//! Spike control-flow statements (mirrors the hand parser's
//! `stmt.rs` if/while/do/for/switch/try productions).

use super::decl::var_binding;
use super::error::SpikeError;
use super::stmt::{block_body, stmt_list};
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, emit_now, expect_insert, expect_skip, ident_text,
    ident_tok, kind_is, peek_if, peek_map, separated1, skip_to_match, state_ctx, terminator,
    tok_at, token_if,
};

use super::types::type_parser;
use crate::ast::{Case, Catch, Expr, ForInBinding, ForInit, Param, Stmt, VarDef};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

pub(crate) fn paren_expr<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Expr> {
    expect_insert(ctx, TokenKind::LParen)
        .ignore_then(expr)
        .boxed()
}

pub(crate) fn if_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let else_tail = kind_is(&TokenKind::KwElse)
        .ignore_then(stmt_b.clone())
        .or_not();
    kind_is(&TokenKind::KwIf)
        .ignore_then(paren_expr(ctx, expr.clone()))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b.clone())
        .then(else_tail)
        .map(|((cond, then_branch), else_branch)| Stmt::If {
            cond,
            then_branch: Box::new(then_branch),
            else_branch: else_branch.map(Box::new),
        })
        .boxed()
}

pub(crate) fn while_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwWhile)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b)
        .map(|(cond, body)| Stmt::While {
            cond,
            body: Box::new(body),
        })
        .boxed()
}

pub(crate) fn do_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwDo)
        .ignore_then(stmt_b)
        .then(expect_insert(ctx, TokenKind::KwWhile))
        .then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(terminator(ctx))
        .map(|parts| {
            let ((body, _while_tok), cond) = parts;
            Stmt::DoWhile {
                body: Box::new(body),
                cond,
            }
        })
        .boxed()
}

/// Parse an expression with missing-operand recovery (mirrors the
/// hand parser's recover-mode `parse_expr` dummy): a hard failure
/// rewinds to the expression start, reports its diagnostic once,
/// skips to the next identifier, and yields a placeholder.
fn parse_expr_recovered<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    expr: &BP<'a, Expr>,
) -> Expr {
    let save = inp.save();
    match inp.parse(expr.clone()) {
        Ok(v) => v,
        Err(e) => {
            inp.rewind(save);
            emit_now(inp, e);
            let _ = skip_to_match(inp, &TokenKind::Ident(String::new()));
            let span = super::tokens::peek_span(inp);
            Expr::new(crate::ast::ExprKind::Ident(String::new()), span)
        }
    }
}

/// Token-scan for-header dispatch (mirrors the hand parser's
/// speculative binding + `in` check without speculative emits):
/// true when a depth-0 `in` follows the binding-keyword/name/type
/// prefix (var form, angle-aware) or the init expression (expr
/// form, paren/bracket/brace-aware) before any `;`/`=`/`,`/`)`.
fn scan_for_in(ctxs: &Ctx, start: usize, is_var: bool) -> bool {
    let mut i = start;
    let (mut paren, mut brack, mut brace, mut angle) = (0_usize, 0_usize, 0_usize, 0_usize);
    if is_var {
        i += 2; // var keyword + binding name
    }
    loop {
        let tok = tok_at(ctxs, i);
        match tok.kind {
            TokenKind::Eof => return false,
            TokenKind::KwIn
                if paren == 0 && brack == 0 && brace == 0 && (!is_var || angle == 0) =>
            {
                return true;
            }
            TokenKind::Semi => return false,
            TokenKind::Assign if is_var && angle == 0 => return false,
            TokenKind::Comma if is_var && angle == 0 && paren == 0 && brack == 0 && brace == 0 => {
                return false;
            }
            TokenKind::RParen if paren == 0 && (!is_var || angle == 0) => return false,
            TokenKind::LParen => paren += 1,
            TokenKind::RParen => paren = paren.saturating_sub(1),
            TokenKind::LBracket => brack += 1,
            TokenKind::RBracket => brack = brack.saturating_sub(1),
            TokenKind::LBrace => brace += 1,
            TokenKind::RBrace => {
                if brace == 0 {
                    return false;
                }
                brace -= 1;
            }
            TokenKind::Lt if is_var => angle += 1,
            TokenKind::Gt
            | TokenKind::Shr
            | TokenKind::ShrU
            | TokenKind::GtEq
            | TokenKind::ShrAssign
            | TokenKind::ShrUAssign
                if is_var =>
            {
                angle = angle.saturating_sub(1);
            }
            _ => {}
        }
        i += 1;
        if i > start + 4096 {
            return false;
        }
    }
}

fn for_binding<'a>(ctx: &Ctx, noin: BP<'a, Expr>) -> BP<'a, ForInBinding> {
    let var_form = token_if("var", |t| {
        matches!(t.kind, TokenKind::KwVar | TokenKind::KwConst)
    })
    .then(ident_tok())
    .then(
        kind_is(&TokenKind::Colon)
            .ignore_then(type_parser(ctx, true))
            .or_not(),
    )
    .map(|((tok, name_tok), ty)| {
        ForInBinding::Var(VarDef {
            attrs: Vec::new(),
            metadata: Vec::new(),
            is_const: matches!(tok.kind, TokenKind::KwConst),
            bindings: vec![crate::ast::VarBinding {
                name: ident_text(&name_tok),
                span: name_tok.span,
                ty,
                init: None,
            }],
            span: tok.span,
        })
    });
    let expr_form = noin.map(ForInBinding::Expr).boxed();
    choice_bp![var_form.boxed(), expr_form,]
}

/// Classic-for tail after the init separator: `cond; step) body`,
/// mirroring the hand parser's `expect(SEMICOLON)` / `expect(RPAREN)`
/// skip recovery and missing-operand expression recovery.
fn parse_classic_tail<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    expr: &BP<'a, Expr>,
    stmt_b: &BP<'a, Stmt>,
) -> Result<(Option<Expr>, Option<Expr>, Stmt), SpikeError> {
    let cond = if peek_map(inp, |t| matches!(t.kind, TokenKind::Semi)).unwrap_or(false) {
        None
    } else {
        Some(parse_expr_recovered(inp, expr))
    };
    expect_skip(inp, &TokenKind::Semi);
    let step = if peek_map(inp, |t| matches!(t.kind, TokenKind::RParen)).unwrap_or(false) {
        None
    } else {
        Some(parse_expr_recovered(inp, expr))
    };
    expect_skip(inp, &TokenKind::RParen);
    let body = inp.parse(stmt_b.clone())?;
    Ok((cond, step, body))
}

pub(crate) fn for_stmt<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    noin: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let each = kind_is(&TokenKind::KwEach)
        .to(true)
        .or(empty::<_, super::tokens::SpikeExtra>().to(false));
    let lparen = kind_is(&TokenKind::LParen).or_not().try_map(|got, span| {
        got.ok_or_else(|| {
            SpikeError::text(
                span,
                "Syntax error: expecting left parenthesis before the identifier.".to_string(),
            )
        })
    });
    // `each` is only known at runtime; the for-in alternative
    // has it cleared, and the wrapper below re-applies it.
    let binding_p = for_binding(ctx, noin);
    let var_kw_p = token_if("var", |t| {
        matches!(t.kind, TokenKind::KwVar | TokenKind::KwConst)
    })
    .boxed();
    let bindings_p = separated1(
        var_binding(ctx, expr.clone()),
        var_binding(ctx, expr.clone()),
    )
    .boxed();
    let rest = custom::<_, &[Token], Stmt, SpikeExtra>(move |inp| {
        let idx = cursor_index(inp);
        let ctxs = state_ctx(inp.state()).clone();
        let is_var = inp.state().pending.last().map_or_else(
            || {
                matches!(
                    tok_at(&ctxs, idx).kind,
                    TokenKind::KwVar | TokenKind::KwConst
                )
            },
            |front| matches!(front.kind, TokenKind::KwVar | TokenKind::KwConst),
        );
        if scan_for_in(&ctxs, idx, is_var) {
            let binding = inp.parse(binding_p.clone())?;
            inp.parse(kind_is(&TokenKind::KwIn))?;
            let target = inp.parse(expr.clone())?;
            inp.parse(expect_insert(&ctxs, TokenKind::RParen))?;
            let body = inp.parse(stmt_b.clone())?;
            return Ok(Stmt::ForIn {
                each: false,
                binding,
                target,
                body: Box::new(body),
            });
        }
        if is_var {
            let tok = inp.parse(var_kw_p.clone())?;
            let bindings = inp.parse(bindings_p.clone())?;
            expect_skip(inp, &TokenKind::Semi);
            let (cond, step, body) = parse_classic_tail(inp, &expr, &stmt_b)?;
            return Ok(Stmt::For {
                init: Some(ForInit::Var(VarDef {
                    attrs: Vec::new(),
                    metadata: Vec::new(),
                    is_const: matches!(tok.kind, TokenKind::KwConst),
                    bindings,
                    span: tok.span,
                })),
                cond,
                step,
                body: Box::new(body),
            });
        }
        let init = if peek_map(inp, |t| matches!(t.kind, TokenKind::Semi)).unwrap_or(false) {
            None
        } else {
            Some(parse_expr_recovered(inp, &expr))
        };
        expect_skip(inp, &TokenKind::Semi);
        let (cond, step, body) = parse_classic_tail(inp, &expr, &stmt_b)?;
        Ok(Stmt::For {
            init: init.map(ForInit::Expr),
            cond,
            step,
            body: Box::new(body),
        })
    })
    .boxed();
    let normal = kind_is(&TokenKind::KwFor)
        .ignore_then(each)
        .then(lparen)
        .then(rest.map_with(|stmt, extra| (stmt, extra.span().start)))
        .map(
            |((each_flag, _lparen_tok), (stmt, init_idx)): (
                (bool, super::tokens::Tok<'_>),
                (Stmt, usize),
            )| (each_flag, stmt, init_idx),
        )
        .validate(|parts: (bool, Stmt, usize), _extra, emit| {
            let (each_flag, stmt, init_idx) = parts;
            if each_flag {
                if let Stmt::ForIn {
                    binding,
                    target,
                    body,
                    ..
                } = stmt
                {
                    return (
                        each_flag,
                        Stmt::ForIn {
                            each: true,
                            binding,
                            target,
                            body,
                        },
                        init_idx,
                    );
                }
                // Classic header after `each`: production reports
                // this at the (rewound) init position.
                emit.emit(SpikeError::text(
                    SimpleSpan::from(init_idx..init_idx),
                    "`each` is only valid in `for each..in`".to_string(),
                ));
            }
            (each_flag, stmt, init_idx)
        })
        .map(|(each_flag, stmt, _span)| match stmt {
            Stmt::ForIn {
                binding,
                target,
                body,
                ..
            } => Stmt::ForIn {
                each: each_flag,
                binding,
                target,
                body,
            },
            other => other,
        })
        .boxed();
    let bad_header = kind_is(&TokenKind::KwFor)
        .ignore_then(kind_is(&TokenKind::KwEach).or_not())
        .ignore_then(peek_if("missing left parenthesis", |t| {
            !matches!(t.kind, TokenKind::LParen)
        }))
        .ignore_then(super::stmt::synchronize())
        .validate(|start, _, emit| {
            emit.emit(SpikeError::text(
                SimpleSpan::from(start..start),
                "Syntax error: expecting left parenthesis before the identifier.".to_string(),
            ));
            Stmt::Error("Syntax error.".to_string())
        })
        .boxed();
    choice_bp![bad_header, normal]
}

pub(crate) fn switch_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let case_body = stmt_list(
        ctx,
        stmt_b.clone(),
        &[TokenKind::KwCase, TokenKind::KwDefault, TokenKind::RBrace],
    );
    let case_alt = kind_is(&TokenKind::KwCase)
        .ignore_then(expr.clone())
        .then(expect_insert(ctx, TokenKind::Colon))
        .then(case_body.clone())
        .map(|((value, _colon), body)| Case {
            value: Some(value),
            body,
        });
    let default_alt = kind_is(&TokenKind::KwDefault)
        .ignore_then(expect_insert(ctx, TokenKind::Colon))
        .ignore_then(case_body)
        .map(|body| Case { value: None, body });
    // Bad case head (mirrors `bad_case_head`, `Parser.java:3673-3678`):
    // neither `case` nor `default` is the CaseLabel diagnostic, then
    // skip to the switch close and `match(COLON)` cascades.
    let bad_head = custom::<_, &[crate::lexer::Token], Case, super::tokens::SpikeExtra>(|inp| {
        let idx = super::tokens::cursor_index(inp);
        let boundary = super::tokens::peek_map(inp, |t| {
            matches!(
                t.kind,
                TokenKind::KwCase | TokenKind::KwDefault | TokenKind::RBrace | TokenKind::Eof
            )
        })
        .unwrap_or(true);
        if boundary {
            return Err(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Expecting CaseLabel.".to_string(),
            ));
        }
        inp.state().config_errors.push(SpikeError::text(
            SimpleSpan::from(idx..idx),
            "Expecting CaseLabel.".to_string(),
        ));
        while let Some(kind) = super::tokens::peek_map(inp, |t| t.kind.clone()) {
            if matches!(kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            super::tokens::take_next(inp);
        }
        let colon_idx = super::tokens::cursor_index(inp);
        inp.state().config_errors.push(SpikeError::expecting(
            SimpleSpan::from(colon_idx..colon_idx),
            "colon",
        ));
        let span = super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).span;
        Ok(Case {
            value: Some(Expr::new(crate::ast::ExprKind::Ident(String::new()), span)),
            body: Vec::new(),
        })
    });
    let cases = case_alt
        .or(default_alt)
        .or(bad_head)
        .repeated()
        .collect::<Vec<_>>();
    kind_is(&TokenKind::KwSwitch)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(expect_insert(ctx, TokenKind::LBrace))
        .then(cases)
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map(|(scrutinee, cases)| Stmt::Switch { scrutinee, cases })
        .boxed()
}

pub(crate) fn try_stmt<'a>(ctx: &Ctx, expr_b: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let catch_alt = kind_is(&TokenKind::KwCatch)
        .ignore_then(expect_insert(ctx, TokenKind::LParen))
        .then(expect_insert(ctx, TokenKind::Ident(String::new())))
        .then(
            kind_is(&TokenKind::Colon)
                .ignore_then(type_parser(ctx, true))
                .or_not(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(block_body(ctx, stmt_b.clone()))
        .map(|parts| {
            let (((_lparen, name_tok), ty), (body, _close)) = parts;
            Catch {
                param: Param {
                    name: ident_text(&name_tok),
                    span: name_tok.span,
                    ty,
                    default: None,
                    rest: false,
                },
                body: Box::new(Stmt::Block(body)),
            }
        });
    let finally_alt = kind_is(&TokenKind::KwFinally)
        .ignore_then(block_body(ctx, stmt_b.clone()))
        .map(|(stmts, _close)| Box::new(Stmt::Block(stmts)));
    let catches_p = catch_alt.repeated().collect::<Vec<_>>().boxed();
    let finally_p = finally_alt.or_not().boxed();
    let body_p = block_body(ctx, stmt_b).boxed();
    // Naked-try recovery (mirrors `recover_try_cascade`): the missing
    // catch/finally diagnostic, then the following expression is
    // parsed as try-block content and a terminating `;` raises the
    // rightbrace cascade. Non-recovery parses keep the single error
    // (the driver keeps the first diagnostic either way).
    custom::<_, &[crate::lexer::Token], Stmt, super::tokens::SpikeExtra>(move |inp| {
        inp.parse(kind_is(&TokenKind::KwTry))?;
        let (stmts, _close) = inp.parse(body_p.clone())?;
        let catches = inp.parse(catches_p.clone())?;
        let finally = inp.parse(finally_p.clone())?;
        if catches.is_empty() && finally.is_none() {
            let idx = super::tokens::cursor_index(inp);
            inp.state().config_errors.push(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Syntax error: expecting a catch or a finally clause.".to_string(),
            ));
            match super::tokens::peek_map(inp, |t| t.kind.clone()) {
                Some(TokenKind::RBrace | TokenKind::Eof) | None => {}
                Some(TokenKind::Semi) => {
                    let semi_idx = super::tokens::cursor_index(inp);
                    inp.state().config_errors.push(SpikeError::text(
                        SimpleSpan::from(semi_idx..semi_idx),
                        "Syntax error: expecting rightbrace before semicolon.".to_string(),
                    ));
                    super::tokens::take_next(inp);
                }
                Some(_) => match inp.parse(expr_b.clone()) {
                    Ok(_) => {
                        if super::tokens::peek_map(inp, |t| matches!(t.kind, TokenKind::Semi))
                            .unwrap_or(false)
                        {
                            let semi_idx = super::tokens::cursor_index(inp);
                            inp.state().config_errors.push(SpikeError::text(
                                SimpleSpan::from(semi_idx..semi_idx),
                                "Syntax error: expecting rightbrace before semicolon.".to_string(),
                            ));
                            super::tokens::take_next(inp);
                        }
                    }
                    Err(e) => {
                        let pe = e.to_parse_error(super::tokens::state_ctx(inp.state()));
                        inp.state()
                            .config_errors
                            .push(SpikeError::text(SimpleSpan::from(idx..idx), pe.message));
                    }
                },
            }
        }
        Ok(Stmt::Try {
            body: Box::new(Stmt::Block(stmts)),
            catches,
            finally,
        })
    })
    .boxed()
}
