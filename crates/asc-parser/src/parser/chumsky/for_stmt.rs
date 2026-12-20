//! `for` / `for each` statements: deterministic header dispatch
//! (split from `control` for the layout cap).

use super::decl::var_binding;
use super::error::SpikeError;
use super::tokens::{
    BP, Ctx, SpikeExtra, Tok, choice_bp, cursor_index, emit_now, expect_insert, expect_skip,
    ident_text, ident_tok, kind_is, peek_if, peek_map, separated1, skip_to_match, state_ctx,
    tok_at, token_if,
};
use super::types::type_parser;
use crate::ast::{Expr, ForInBinding, ForInit, Stmt, StmtKind, VarDef};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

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
            let _ = skip_to_match(inp, &TokenKind::Ident(ash_ids::Symbol::empty()));
            let span = super::tokens::peek_span(inp);
            Expr::new(crate::ast::ExprKind::Ident(ash_ids::Symbol::empty()), span)
        }
    }
}

/// Parse a comma-separated expression list (classic-for init /
/// cond / step take full Expressions in the reference grammar):
/// a multi-item list folds to a `Paren` node, a single
/// expression stays bare.
fn parse_expr_list_recovered<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    expr: &BP<'a, Expr>,
) -> Expr {
    let first = parse_expr_recovered(inp, expr);
    if !peek_map(inp, |t| matches!(t.kind, TokenKind::Comma)).unwrap_or(false) {
        return first;
    }
    let span = first.span;
    let mut items = vec![first];
    while peek_map(inp, |t| matches!(t.kind, TokenKind::Comma)).unwrap_or(false) {
        let _ = inp.parse(kind_is(&TokenKind::Comma));
        items.push(parse_expr_recovered(inp, expr));
    }
    Expr::new(crate::ast::ExprKind::Paren(items), span)
}

/// Token-scan for-header dispatch (mirrors the hand parser's
/// speculative binding + `in` check without speculative emits):
/// true when a depth-0 `in` follows the binding-keyword/name/type
/// prefix (var form, angle-aware) or the init expression (expr
/// form, paren/bracket/brace-aware) before any `;`/`=`/`,`/`)`.
fn scan_for_in(ctxs: &Ctx, start: usize, is_var: bool) -> bool {
    let mut i = start;
    let (mut paren_n, mut bracket_n, mut curly_n, mut angle_n) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    if is_var {
        i += 2; // var keyword + binding name
    }
    loop {
        let tok = tok_at(ctxs, i);
        match tok.kind {
            TokenKind::KwIn
                if paren_n == 0 && bracket_n == 0 && curly_n == 0 && (!is_var || angle_n == 0) =>
            {
                return true;
            }
            TokenKind::Eof | TokenKind::Semi => return false,
            TokenKind::Assign if is_var && angle_n == 0 => return false,
            TokenKind::Comma
                if is_var && angle_n == 0 && paren_n == 0 && bracket_n == 0 && curly_n == 0 =>
            {
                return false;
            }
            TokenKind::RParen if paren_n == 0 && (!is_var || angle_n == 0) => return false,
            TokenKind::LParen => paren_n += 1,
            TokenKind::RParen => paren_n = paren_n.saturating_sub(1),
            TokenKind::LBracket => bracket_n += 1,
            TokenKind::RBracket => bracket_n = bracket_n.saturating_sub(1),
            TokenKind::LBrace => curly_n += 1,
            TokenKind::RBrace => {
                if curly_n == 0 {
                    return false;
                }
                curly_n -= 1;
            }
            TokenKind::Lt if is_var => angle_n += 1,
            TokenKind::Gt
            | TokenKind::Shr
            | TokenKind::ShrU
            | TokenKind::GtEq
            | TokenKind::ShrAssign
            | TokenKind::ShrUAssign
                if is_var =>
            {
                angle_n = angle_n.saturating_sub(1);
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
            id: crate::ast::UNNUMBERED_NODE,
            attrs: crate::ast::Attrs::default(),
            metadata: Vec::new(),
            is_const: matches!(tok.kind, TokenKind::KwConst),
            bindings: vec![crate::ast::VarBinding {
                id: crate::ast::UNNUMBERED_NODE,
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
        Some(parse_expr_list_recovered(inp, expr))
    };
    expect_skip(inp, &TokenKind::Semi);
    let step = if peek_map(inp, |t| matches!(t.kind, TokenKind::RParen)).unwrap_or(false) {
        None
    } else {
        Some(parse_expr_list_recovered(inp, expr))
    };
    expect_skip(inp, &TokenKind::RParen);
    let body = inp.parse(stmt_b.clone())?;
    Ok((cond, step, body))
}

/// Committed for-in branch (the token scan already decided).
fn for_in_rest<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    binding_p: &BP<'a, ForInBinding>,
    expr: &BP<'a, Expr>,
    stmt_b: &BP<'a, Stmt>,
    ctxs: &Ctx,
) -> Result<Stmt, SpikeError> {
    let binding = inp.parse(binding_p.clone())?;
    inp.parse(kind_is(&TokenKind::KwIn))?;
    let target = inp.parse(expr.clone())?;
    inp.parse(expect_insert(ctxs, TokenKind::RParen))?;
    let body = inp.parse(stmt_b.clone())?;
    Ok(Stmt::new(StmtKind::ForIn {
        each: false,
        binding,
        target,
        body: Box::new(body),
    }))
}

/// Committed classic-var branch.
fn classic_var_rest<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    var_kw_p: &BP<'a, Tok<'a>>,
    var_bindings_p: &BP<'a, Vec<crate::ast::VarBinding>>,
    expr: &BP<'a, Expr>,
    stmt_b: &BP<'a, Stmt>,
) -> Result<Stmt, SpikeError> {
    let tok = inp.parse(var_kw_p.clone())?;
    let bindings = inp.parse(var_bindings_p.clone())?;
    expect_skip(inp, &TokenKind::Semi);
    let (cond, step, body) = parse_classic_tail(inp, expr, stmt_b)?;
    Ok(Stmt::new(StmtKind::For {
        init: Some(ForInit::Var(VarDef {
            id: crate::ast::UNNUMBERED_NODE,
            attrs: crate::ast::Attrs::default(),
            metadata: Vec::new(),
            is_const: matches!(tok.kind, TokenKind::KwConst),
            bindings,
            span: tok.span,
        })),
        cond,
        step,
        body: Box::new(body),
    }))
}

/// Committed classic-expression branch.
fn classic_expr_rest<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    expr: &BP<'a, Expr>,
    stmt_b: &BP<'a, Stmt>,
) -> Result<Stmt, SpikeError> {
    let init = if peek_map(inp, |t| matches!(t.kind, TokenKind::Semi)).unwrap_or(false) {
        None
    } else {
        Some(parse_expr_list_recovered(inp, expr))
    };
    expect_skip(inp, &TokenKind::Semi);
    let (cond, step, body) = parse_classic_tail(inp, expr, stmt_b)?;
    Ok(Stmt::new(StmtKind::For {
        init: init.map(ForInit::Expr),
        cond,
        step,
        body: Box::new(body),
    }))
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
    let for_binding_p = for_binding(ctx, noin);
    let var_kw_p = token_if("var", |t| {
        matches!(t.kind, TokenKind::KwVar | TokenKind::KwConst)
    })
    .boxed();
    let var_bindings_p = separated1(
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
            return for_in_rest(inp, &for_binding_p, &expr, &stmt_b, &ctxs);
        }
        if is_var {
            return classic_var_rest(inp, &var_kw_p, &var_bindings_p, &expr, &stmt_b);
        }
        classic_expr_rest(inp, &expr, &stmt_b)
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
                if let StmtKind::ForIn {
                    binding,
                    target,
                    body,
                    ..
                } = stmt.kind
                {
                    return (
                        each_flag,
                        Stmt::new(StmtKind::ForIn {
                            each: true,
                            binding,
                            target,
                            body,
                        }),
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
        .map(|(each_flag, stmt, _span)| match stmt.kind {
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => Stmt::new(StmtKind::ForIn {
                each: each_flag,
                binding,
                target,
                body,
            }),
            other => Stmt::new(other),
        })
        .boxed();
    choice_bp![bad_header_parser(), normal]
}

/// `for` without `(`: report the fixed left-paren diagnostic and
/// synchronize past the would-be header.
fn bad_header_parser<'a>() -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwFor)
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
            Stmt::new(StmtKind::Error("Syntax error.".to_string()))
        })
        .boxed()
}
