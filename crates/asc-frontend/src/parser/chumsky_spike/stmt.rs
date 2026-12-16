//! Spike statement grammar (mirrors the hand parser's `stmt.rs`,
//! `program.rs` statement dispatch, and `decl.rs` declarations)
//! plus the statement-loop recovery wrapper.

use super::control::{do_stmt, for_stmt, if_stmt, switch_stmt, try_stmt, while_stmt};
use super::decl::var_binding;
use super::error::SpikeError;
use super::expr::expr_parser_no_in;
use super::simple::{
    default_xml_stmt, expr_stmt, import_stmt, include_stmt, jump_stmt, labeled_stmt,
    namespace_stmt, return_stmt, super_stmt, throw_stmt, use_stmt, with_stmt,
};
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, expect_insert, ident_tok, kind_is, peek_if,
    peek_map, separated1, terminator, tok_at, token_if,
};
use crate::ast::{Expr, Stmt, VarDef};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// Statement parser (the recursive handle body). `expr` is the
/// normal expression parser; `noin_expr` disables `in` for
/// `for-in` binding targets; `stmt_b` is this parser's own handle.
pub(crate) fn stmt_parser<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    recursive::<'a, 'a, &'a [Token], Stmt, super::tokens::SpikeExtra, _, _>(|stmt| {
        let stmt_b: BP<'a, Stmt> = super::tokens::guarded_stmt(stmt.boxed());
        let noin = expr_parser_no_in(ctx, stmt_b.clone());
        super::program::stmt_or_decl(ctx, expr.clone(), noin, stmt_b)
    })
    .boxed()
}

/// Function/try/class body: `{` (insert-recovered), statements,
/// `}` (insert-recovered). Returns the statements and the span of
/// the closing token.
pub(crate) fn block_body<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, (Vec<Stmt>, Span)> {
    let body = expect_insert(ctx, TokenKind::LBrace)
        .ignore_then(stmt_list(ctx, stmt_b, &[TokenKind::RBrace]))
        .then(expect_insert(ctx, TokenKind::RBrace))
        .map(|(stmts, close)| (stmts, close.span))
        .boxed();
    super::tokens::guarded(body)
}

fn is_stmt_starter(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::KwVar
            | TokenKind::KwConst
            | TokenKind::KwFunction
            | TokenKind::KwClass
            | TokenKind::KwInterface
            | TokenKind::KwImport
            | TokenKind::KwReturn
            | TokenKind::KwIf
            | TokenKind::KwWhile
            | TokenKind::KwFor
            | TokenKind::KwSwitch
            | TokenKind::KwTry
            | TokenKind::KwThrow
            | TokenKind::KwBreak
            | TokenKind::KwContinue
            | TokenKind::KwWith
            | TokenKind::KwUse
            | TokenKind::KwPackage
            | TokenKind::KwNamespace
    )
}

/// Definition-only statement dispatch (the `parse_stmt_or_decl_with_attrs`
/// arms): used when attribute keywords precede the item, where
/// production commits to a definition production instead of trying
/// general statements first.
pub(crate) fn decl_body<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    choice_bp![
        var_stmt(ctx, expr.clone()),
        super::decl_spike::function_decl_stmt(ctx, expr.clone(), stmt_b.clone()),
        super::decl_spike::class_stmt(ctx, expr.clone(), stmt_b.clone()),
        super::decl_spike::interface_stmt(ctx, expr.clone(), stmt_b.clone()),
        import_stmt(ctx),
        include_stmt(ctx),
        namespace_stmt(ctx, expr.clone()),
        default_xml_stmt(ctx, expr),
    ]
}

/// One skipped-token step for recovery: a balanced group, or a
/// single token that is not a recovery boundary (mirrors the hand
/// parser's `synchronize`, minus its first-opener quirk).
pub(crate) fn skip_element<'a>(ctx: &Ctx) -> BP<'a, ()> {
    recursive::<'a, 'a, &'a [Token], (), super::tokens::SpikeExtra, _, _>(|group| {
        let group_b: BP<'a, ()> = super::tokens::guarded(group.boxed());
        let opener = |open: TokenKind, close: TokenKind| {
            let close_b = close.clone();
            kind_is(&open)
                .ignore_then(group_b.clone().repeated().collect::<Vec<_>>())
                .then_ignore(kind_is(&close_b).or_not().ignored())
                .to(())
                .boxed()
        };
        let single = token_if("input", |t| {
            !is_stmt_starter(&t.kind)
                && !matches!(
                    t.kind,
                    TokenKind::Semi
                        | TokenKind::RBrace
                        | TokenKind::LBrace
                        | TokenKind::LParen
                        | TokenKind::LBracket
                )
        })
        .ignored();
        let _ = ctx;
        choice_bp![
            opener(TokenKind::LParen, TokenKind::RParen),
            opener(TokenKind::LBrace, TokenKind::RBrace),
            opener(TokenKind::LBracket, TokenKind::RBracket),
            single.boxed(),
        ]
    })
    .boxed()
}

/// Skip after a committed statement error, preserving enclosing closers and
/// ignoring statement keywords inside groups opened by the skipped text.
pub(crate) fn synchronize<'a>() -> BP<'a, usize> {
    custom::<_, &[Token], usize, SpikeExtra>(|inp| {
        let start = cursor_index(inp);
        let mut depth = 0_usize;
        let mut first = true;
        loop {
            let kind = peek_map(inp, |t| {
                if matches!(
                    t.kind,
                    TokenKind::LBrace | TokenKind::LParen | TokenKind::LBracket
                ) {
                    1
                } else if matches!(
                    t.kind,
                    TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket
                ) {
                    2
                } else if matches!(t.kind, TokenKind::Semi) {
                    3
                } else if is_stmt_starter(&t.kind) {
                    4
                } else {
                    0
                }
            });
            match kind {
                None => break,
                Some(1) if !first => depth += 1,
                Some(2) if depth > 0 => depth -= 1,
                Some(2)
                    if depth == 0
                        && peek_map(inp, |t| matches!(t.kind, TokenKind::RBrace))
                            .unwrap_or(false) =>
                {
                    break;
                }
                Some(3) if depth == 0 => {
                    super::tokens::take_next(inp);
                    break;
                }
                Some(4) if depth == 0 => break,
                _ => {}
            }
            super::tokens::take_next(inp);
            first = false;
        }
        Ok(start)
    })
    .boxed()
}

/// Statement-loop recovery (mirrors `Parser::recover` +
/// `synchronize`): on failure, consume at least one token (the
/// hand parser's progress guarantee), skip to a boundary (`;`
/// left for the empty-statement parser, `}`/statement starter
/// left unconsumed), and yield an `Error` placeholder statement.
pub(crate) fn recoverable<'a>(ctx: &Ctx, inner: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let skip_rest = skip_element(ctx).repeated().collect::<Vec<_>>();
    let recovery = super::tokens::any_tok()
        .ignored()
        .then(skip_rest)
        .try_map_with(|value, extra| {
            extra.state().recovered_error = true;
            Ok(value)
        })
        .to(Stmt::Error("Syntax error.".to_string()));
    inner
        .recover_with(chumsky::recovery::via_parser(recovery))
        .boxed()
}

/// `CONFIG::name { … }` conditional block (mirrors the hand parser's
/// `parse_config_block_stmt`): the body is always parsed; a truthy
/// define (trimmed value != `"false"`) splices it as a block, a falsy
/// define drops it, and an undefined name emits the reference's
/// `Access of undefined property {name}.` at the name.
fn config_block_stmt<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let cfg = token_if(
        "identifier",
        |t| matches!(&t.kind, TokenKind::Ident(n) if n == "CONFIG"),
    );
    cfg.then_ignore(kind_is(&TokenKind::ColonColon))
        .then(ident_tok())
        .then(block_body(ctx, stmt_b))
        .validate(|((_, name_tok), (body, _close)), extra, emit| {
            let name = match &name_tok.kind {
                TokenKind::Ident(s) => s.clone(),
                _ => "?".to_string(),
            };
            match extra.state().defines.get(&name) {
                Some(value) if value.trim() != "false" => Stmt::Block(body),
                Some(_) => Stmt::Empty,
                None => {
                    let name_idx = extra.span().start.saturating_add(2);
                    emit.emit(SpikeError::at(
                        SimpleSpan::from(name_idx..name_idx),
                        format!("Access of undefined property {name}."),
                    ));
                    Stmt::Empty
                }
            }
        })
        .boxed()
}

/// Guarded statement repetition: parse statements (each under
/// recovery) until a stop token or end of input.
pub(crate) fn stmt_list<'a>(
    ctx: &Ctx,
    stmt_b: BP<'a, Stmt>,
    stops: &[TokenKind],
) -> BP<'a, Vec<Stmt>> {
    let stop_kinds: Vec<std::mem::Discriminant<TokenKind>> =
        stops.iter().map(std::mem::discriminant).collect();
    let guard = peek_if("statement", move |t| {
        !stop_kinds.contains(&std::mem::discriminant(&t.kind))
    });
    guard
        .ignore_then(recoverable(ctx, stmt_b))
        .repeated()
        .collect::<Vec<_>>()
        .boxed()
}

#[allow(
    clippy::too_many_lines,
    reason = "flat first-token statement dispatch table"
)]
pub(crate) fn stmt_body<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    noin: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let block = kind_is(&TokenKind::LBrace)
        .ignore_then(stmt_list(ctx, stmt_b.clone(), &[TokenKind::RBrace]))
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map(Stmt::Block)
        .boxed();
    let block = super::tokens::guarded(block);
    let empty = kind_is(&TokenKind::Semi).to(Stmt::Empty).boxed();
    let var = var_stmt(ctx, expr.clone());
    let function = super::decl_spike::function_decl_stmt(ctx, expr.clone(), stmt_b.clone());
    let class = super::decl_spike::class_stmt(ctx, expr.clone(), stmt_b.clone());
    let interface = super::decl_spike::interface_stmt(ctx, expr.clone(), stmt_b.clone());
    let if_s = if_stmt(ctx, expr.clone(), stmt_b.clone());
    let while_s = while_stmt(ctx, expr.clone(), stmt_b.clone());
    let do_s = do_stmt(ctx, expr.clone(), stmt_b.clone());
    let for_s = for_stmt(ctx, expr.clone(), noin, stmt_b.clone());
    let switch_s = switch_stmt(ctx, expr.clone(), stmt_b.clone());
    let try_s = try_stmt(ctx, stmt_b.clone());
    let return_s = return_stmt(ctx, expr.clone());
    let break_s = jump_stmt(ctx, true);
    let continue_s = jump_stmt(ctx, false);
    let throw_s = throw_stmt(ctx, expr.clone());
    let with_s = with_stmt(ctx, expr.clone(), stmt_b.clone());
    let use_s = use_stmt(ctx);
    let super_s = super_stmt(ctx, expr.clone());
    let import_s = import_stmt(ctx);
    let include_s = include_stmt(ctx);
    let namespace_s = namespace_stmt(ctx, expr.clone());
    let default_xml_s = default_xml_stmt(ctx, expr.clone());
    let labeled_s = labeled_stmt(ctx, stmt_b.clone());
    let config_s = config_block_stmt(ctx, stmt_b);
    let expr_s = expr_stmt(ctx, expr);
    custom::<_, &[Token], Stmt, SpikeExtra>(move |inp| {
        let ctx = super::tokens::state_ctx(inp.state()).clone();
        let kind = peek_map(inp, |t| match t.kind {
            TokenKind::LBrace => 1_u8,
            TokenKind::Semi => 2,
            TokenKind::KwVar | TokenKind::KwConst => 3,
            TokenKind::KwFunction => 4,
            TokenKind::KwClass => 5,
            TokenKind::KwInterface => 6,
            TokenKind::KwIf => 7,
            TokenKind::KwWhile => 8,
            TokenKind::KwDo => 9,
            TokenKind::KwFor => 10,
            TokenKind::KwSwitch => 11,
            TokenKind::KwTry => 12,
            TokenKind::KwReturn => 13,
            TokenKind::KwBreak => 14,
            TokenKind::KwContinue => 15,
            TokenKind::KwThrow => 16,
            TokenKind::KwWith => 17,
            TokenKind::KwUse => 18,
            TokenKind::KwSuper => 19,
            TokenKind::KwImport => 20,
            TokenKind::KwInclude => 21,
            TokenKind::KwNamespace => 22,
            TokenKind::KwDefault => 23,
            _ => 0,
        })
        .unwrap_or(0);
        match kind {
            1 => inp.parse(block.clone()),
            2 => inp.parse(empty.clone()),
            3 => inp.parse(var.clone()),
            4 => inp.parse(function.clone()),
            5 => inp.parse(class.clone()),
            6 => inp.parse(interface.clone()),
            7 => inp.parse(if_s.clone()),
            8 => inp.parse(while_s.clone()),
            9 => inp.parse(do_s.clone()),
            10 => inp.parse(for_s.clone()),
            11 => inp.parse(switch_s.clone()),
            12 => inp.parse(try_s.clone()),
            13 => inp.parse(return_s.clone()),
            14 => inp.parse(break_s.clone()),
            15 => inp.parse(continue_s.clone()),
            16 => inp.parse(throw_s.clone()),
            17 => inp.parse(with_s.clone()),
            18 => inp.parse(use_s.clone()),
            19 => {
                let checkpoint = inp.save();
                if let Ok(stmt) = inp.parse(super_s.clone()) {
                    Ok(stmt)
                } else {
                    inp.rewind(checkpoint);
                    inp.parse(expr_s.clone())
                }
            }
            20 => inp.parse(import_s.clone()),
            21 => inp.parse(include_s.clone()),
            22 => inp.parse(namespace_s.clone()),
            23 => inp.parse(default_xml_s.clone()),
            _ => {
                let idx = cursor_index(inp);
                let cur = tok_at(&ctx, idx);
                let next = tok_at(&ctx, idx + 1);
                // `CONFIG::name { … }` is a conditional block only when
                // a `{` follows the name (mirrors the hand parser's
                // rewind); otherwise it is an expression statement.
                if matches!(&cur.kind, TokenKind::Ident(n) if n == "CONFIG")
                    && matches!(next.kind, TokenKind::ColonColon)
                    && matches!(tok_at(&ctx, idx + 2).kind, TokenKind::Ident(_))
                    && matches!(tok_at(&ctx, idx + 3).kind, TokenKind::LBrace)
                {
                    inp.parse(config_s.clone())
                } else if matches!(cur.kind, TokenKind::Ident(_))
                    && matches!(next.kind, TokenKind::Colon)
                {
                    inp.parse(labeled_s.clone())
                } else {
                    inp.parse(expr_s.clone())
                }
            }
        }
    })
    .boxed()
}

fn var_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let kw = token_if("var", |t| {
        matches!(t.kind, TokenKind::KwVar | TokenKind::KwConst)
    });
    let bindings = separated1(var_binding(ctx, expr.clone()), var_binding(ctx, expr));
    kw.then(bindings)
        .then_ignore(terminator(ctx))
        .map(|(tok, bindings)| {
            Stmt::Var(VarDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
                is_const: matches!(tok.kind, TokenKind::KwConst),
                bindings,
                span: tok.span,
            })
        })
        .boxed()
}
