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
    choice_bp, cursor_index, expect_insert, ident_text, ident_tok, kind_is, peek_if, peek_kind,
    peek_map, separated1, terminator, tok_at, token_if, Ctx, SpikeExtra, BP,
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
        function_decl_stmt(ctx, expr.clone(), stmt_b.clone()),
        class_stmt(ctx, expr.clone(), stmt_b.clone()),
        interface_stmt(ctx, expr.clone(), stmt_b.clone()),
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
                    break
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
    let function = function_decl_stmt(ctx, expr.clone(), stmt_b.clone());
    let class = class_stmt(ctx, expr.clone(), stmt_b.clone());
    let interface = interface_stmt(ctx, expr.clone(), stmt_b.clone());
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
    let labeled_s = labeled_stmt(ctx, stmt_b);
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
                if matches!(cur.kind, TokenKind::Ident(_)) && matches!(next.kind, TokenKind::Colon)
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
    let body_missing = synchronize().validate(|idx, _, emit| {
        emit.emit(SpikeError::text(
            SimpleSpan::from(idx..idx),
            "Syntax error: missing left brace ({) before the function body.".to_string(),
        ));
        (None, None)
    });
    let body = choice_bp![
        body_block.boxed(),
        body_semi.boxed(),
        body_newline.boxed(),
        body_missing.boxed(),
    ];
    let declaration_name = custom::<_, &[Token], Option<usize>, SpikeExtra>(|inp| {
        let is_name = |kind: &TokenKind| {
            matches!(
                kind,
                TokenKind::Ident(_) | TokenKind::KwGet | TokenKind::KwSet
            )
        };
        if peek_map(inp, |t| is_name(&t.kind)).unwrap_or(false) {
            return Ok(None);
        }
        let idx = cursor_index(inp);
        loop {
            match peek_map(inp, |t| match &t.kind {
                TokenKind::Ident(_) => 0,
                TokenKind::LBrace | TokenKind::RBrace => 1,
                TokenKind::Semi => 2,
                _ => 3,
            }) {
                Some(3) => super::tokens::take_next(inp),
                Some(2) => {
                    super::tokens::take_next(inp);
                    break;
                }
                _ => break,
            }
        }
        Ok(Some(idx))
    })
    .validate(|idx, extra, emit| {
        if let Some(idx) = idx {
            extra.state().recovered_error = true;
            emit.emit(SpikeError::expecting(
                SimpleSpan::from(idx..idx),
                "identifier",
            ));
        }
    });
    kind_is(&TokenKind::KwFunction)
        .then_ignore(declaration_name)
        .then(function_head(ctx, expr, false))
        .then(body)
        .map(|((tok, head), (body, close_span))| {
            Stmt::Function(FunctionDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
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
                    metadata: Vec::new(),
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
                metadata: Vec::new(),
                name: head.name,
                name_span: head.name_span,
                sig: Box::new(head.sig),
            }
        });
    let member = choice_bp![init_block.map(Some).boxed(), method.map(Some).boxed(),];
    // Member-level recovery (mirrors the class body's per-statement
    // `recover`): a failed member is dropped after consuming at
    // least one token and skipping to the next boundary. Without
    // this, a non-`function` member repeats without progress and
    // chumsky panics. `None` members are filtered out below.
    let skip_rest = skip_element(ctx).repeated().collect::<Vec<_>>();
    let recovery = super::tokens::any_tok().ignored().then(skip_rest).to(None);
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
                metadata: Vec::new(),
                name: ident_text(&name_tok),
                name_span: Some(name_tok.span),
                bases: bases.unwrap_or_default(),
                members,
                span: tok.span,
            })
        })
        .boxed()
}
