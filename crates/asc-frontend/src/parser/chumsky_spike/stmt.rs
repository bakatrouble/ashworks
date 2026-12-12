//! Spike statement grammar (mirrors the hand parser's `stmt.rs`,
//! `program.rs` statement dispatch, and `decl.rs` declarations)
//! plus the statement-loop recovery wrapper.

use super::attrs::{attrs_parser, qualifier_attrs};
use super::control::{do_stmt, for_stmt, if_stmt, switch_stmt, try_stmt, while_stmt};
use super::decl::{function_head, var_binding};
use super::error::SpikeError;
use super::expr::expr_parser_no_in;
use super::postfix::{pop_block, push_block};
use super::simple::{
    default_xml_stmt, expr_stmt, import_stmt, include_stmt, jump_stmt, labeled_stmt,
    namespace_stmt, return_stmt, super_stmt, throw_stmt, use_stmt, with_stmt,
};
use super::tokens::{
    choice_dyn, expect_insert, ident_text, ident_tok, kind_is, peek_if, peek_kind, separated1,
    terminator, token_if, Ctx, BP,
};
use super::types::committed_type;
use crate::ast::{ClassDef, Expr, FunctionDef, InterfaceDef, InterfaceMember, Stmt, VarDef};
use crate::lexer::{Span, Token, TokenKind};
use crate::parser::program::BlockKind;
use chumsky::prelude::*;

/// Statement parser (the recursive handle body). `expr` is the
/// normal expression parser; `noin_expr` disables `in` for
/// `for-in` binding targets; `stmt_b` is this parser's own handle.
pub(crate) fn stmt_parser<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    recursive::<'a, 'a, &'a [Token], Stmt, super::tokens::SpikeExtra, _, _>(|stmt| {
        let stmt_b: BP<'a, Stmt> = super::tokens::guarded(stmt.boxed());
        let noin = expr_parser_no_in(ctx, stmt_b.clone());
        super::program::stmt_or_decl(ctx, expr.clone(), noin, stmt_b)
    })
    .boxed()
}

/// Function/try/class body: `{` (insert-recovered), statements,
/// `}` (insert-recovered). Returns the statements and the span of
/// the closing token.
pub(crate) fn block_body<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, (Vec<Stmt>, Span)> {
    expect_insert(ctx, TokenKind::LBrace)
        .ignore_then(stmt_list(ctx, stmt_b, &[TokenKind::RBrace]))
        .then(expect_insert(ctx, TokenKind::RBrace))
        .map(|(stmts, close)| (stmts, close.span))
        .boxed()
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
    choice_dyn(vec![
        var_stmt(ctx, expr.clone()),
        function_decl_stmt(ctx, expr.clone(), stmt_b.clone()),
        class_stmt(ctx, expr.clone(), stmt_b.clone()),
        interface_stmt(ctx, expr.clone(), stmt_b.clone()),
        import_stmt(ctx),
        include_stmt(ctx),
        namespace_stmt(ctx, expr.clone()),
        default_xml_stmt(ctx, expr),
    ])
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
        choice_dyn(vec![
            opener(TokenKind::LParen, TokenKind::RParen),
            opener(TokenKind::LBrace, TokenKind::RBrace),
            opener(TokenKind::LBracket, TokenKind::RBracket),
            single.boxed(),
        ])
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
    let recovery = any::<_, super::tokens::SpikeExtra>()
        .ignored()
        .then(skip_rest)
        .to(Stmt::Error("Syntax error.".to_string()));
    inner
        .recover_with(chumsky::recovery::via_parser(recovery))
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

pub(crate) fn stmt_body<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    noin: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let block = kind_is(&TokenKind::LBrace)
        .ignore_then(stmt_list(ctx, stmt_b.clone(), &[TokenKind::RBrace]))
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map(Stmt::Block);
    let empty = kind_is(&TokenKind::Semi).to(Stmt::Empty);
    choice_dyn(vec![
        block.boxed(),
        empty.boxed(),
        var_stmt(ctx, expr.clone()),
        function_decl_stmt(ctx, expr.clone(), stmt_b.clone()),
        class_stmt(ctx, expr.clone(), stmt_b.clone()),
        interface_stmt(ctx, expr.clone(), stmt_b.clone()),
        if_stmt(ctx, expr.clone(), stmt_b.clone()),
        while_stmt(ctx, expr.clone(), stmt_b.clone()),
        do_stmt(ctx, expr.clone(), stmt_b.clone()),
        for_stmt(ctx, expr.clone(), noin, stmt_b.clone()),
        switch_stmt(ctx, expr.clone(), stmt_b.clone()),
        try_stmt(ctx, stmt_b.clone()),
        return_stmt(ctx, expr.clone()),
        jump_stmt(ctx, true),
        jump_stmt(ctx, false),
        throw_stmt(ctx, expr.clone()),
        with_stmt(ctx, expr.clone(), stmt_b.clone()),
        use_stmt(ctx),
        super_stmt(ctx, expr.clone()),
        import_stmt(ctx),
        include_stmt(ctx),
        namespace_stmt(ctx, expr.clone()),
        default_xml_stmt(ctx, expr.clone()),
        labeled_stmt(ctx, stmt_b.clone()),
        expr_stmt(ctx, expr),
    ])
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
                is_const: matches!(tok.kind, TokenKind::KwConst),
                bindings,
                span: tok.span,
            })
        })
        .boxed()
}

fn function_decl_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let body_block = peek_kind(&TokenKind::LBrace)
        .ignore_then(push_block(BlockKind::Function))
        .ignore_then(block_body(ctx, stmt_b.clone()))
        .then_ignore(pop_block())
        .map(|(stmts, close)| (Some(stmts), Some(close)));
    let body_semi = kind_is(&TokenKind::Semi)
        .ignore_then(empty::<_, super::tokens::SpikeExtra>().to((None, None)));
    let body_newline = peek_if("newline", |t| t.newline_before)
        .ignore_then(empty::<_, super::tokens::SpikeExtra>().to((None, None)));
    let body_missing = empty::<_, super::tokens::SpikeExtra>().validate(|(), extra, emit| {
        emit.emit(SpikeError {
            start: extra.span().start,
            end: extra.span().start,
            message: "Syntax error: missing left brace ({) before the function body.".to_string(),
        });
        (None, None)
    });
    let body = choice_dyn(vec![
        body_block.boxed(),
        body_semi.boxed(),
        body_newline.boxed(),
        body_missing.boxed(),
    ]);
    kind_is(&TokenKind::KwFunction)
        .then(function_head(ctx, expr, true))
        .then(body)
        .map(|((tok, head), (body, close_span))| {
            Stmt::Function(FunctionDef {
                attrs: Vec::new(),
                name: head.name,
                name_span: head.name_span,
                sig: head.sig,
                body,
                close_span,
                is_getter: head.getter,
                is_setter: head.setter,
                span: tok.span,
            })
        })
        .boxed()
}

fn class_stmt<'a>(ctx: &Ctx, _expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let base = kind_is(&TokenKind::KwExtends)
        .ignore_then(committed_type(ctx))
        .or_not();
    let interfaces = kind_is(&TokenKind::KwImplements)
        .ignore_then(separated1(committed_type(ctx), committed_type(ctx)))
        .or_not();
    kind_is(&TokenKind::KwClass)
        .then(ident_tok())
        .then(base)
        .then(interfaces)
        .then_ignore(expect_insert(ctx, TokenKind::LBrace))
        .then_ignore(push_block(BlockKind::Class))
        .then(stmt_list(ctx, stmt_b, &[TokenKind::RBrace]))
        .then_ignore(pop_block())
        .then(expect_insert(ctx, TokenKind::RBrace))
        .map(
            |(((((tok, name_tok), base), interfaces), members), _close)| {
                Stmt::Class(ClassDef {
                    attrs: Vec::new(),
                    name: ident_text(&name_tok),
                    name_span: Some(name_tok.span),
                    base,
                    interfaces: interfaces.unwrap_or_default(),
                    members,
                    span: tok.span,
                })
            },
        )
        .boxed()
}

fn interface_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let init_block = peek_kind(&TokenKind::LBrace)
        .ignore_then(block_body(ctx, stmt_b.clone()))
        .map(|(stmts, _close)| InterfaceMember::Init(stmts));
    let method = attrs_parser(ctx, expr.clone())
        .then(qualifier_attrs(ctx))
        .then(kind_is(&TokenKind::KwFunction))
        .then(function_head(ctx, expr.clone(), false))
        .then_ignore(terminator(ctx))
        .map(|parts| {
            let (((attrs, quals), _fn_tok), head) = parts;
            let mut combined = attrs;
            combined.extend(quals);
            if head.getter {
                combined.push("get".to_string());
            } else if head.setter {
                combined.push("set".to_string());
            }
            InterfaceMember::Method {
                attrs: combined,
                name: head.name,
                sig: head.sig,
            }
        });
    let member = choice_dyn(vec![init_block.map(Some).boxed(), method.map(Some).boxed()]);
    // Member-level recovery (mirrors the class body's per-statement
    // `recover`): a failed member is dropped after consuming at
    // least one token and skipping to the next boundary. Without
    // this, a non-`function` member repeats without progress and
    // chumsky panics. `None` members are filtered out below.
    let skip_rest = skip_element(ctx).repeated().collect::<Vec<_>>();
    let recovery = any::<_, super::tokens::SpikeExtra>()
        .ignored()
        .then(skip_rest)
        .to(None);
    let member = member.recover_with(chumsky::recovery::via_parser(recovery));
    let guard = peek_if("member", |t| !matches!(t.kind, TokenKind::RBrace));
    let members = guard
        .ignore_then(member)
        .repeated()
        .collect::<Vec<_>>()
        .map(|ms| ms.into_iter().flatten().collect::<Vec<_>>());
    let bases = kind_is(&TokenKind::KwExtends)
        .ignore_then(separated1(committed_type(ctx), committed_type(ctx)))
        .or_not();
    kind_is(&TokenKind::KwInterface)
        .then(ident_tok())
        .then(bases)
        .then_ignore(expect_insert(ctx, TokenKind::LBrace))
        .then_ignore(push_block(BlockKind::Interface))
        .then(members)
        .then_ignore(pop_block())
        .then(expect_insert(ctx, TokenKind::RBrace))
        .map(|parts| {
            let ((((tok, name_tok), bases), members), _close) = parts;
            Stmt::Interface(InterfaceDef {
                attrs: Vec::new(),
                name: ident_text(&name_tok),
                bases: bases.unwrap_or_default(),
                members,
                span: tok.span,
            })
        })
        .boxed()
}
