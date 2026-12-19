//! Chumsky declaration statements: function/class/interface bodies.

use super::attrs::{attrs_parser, qualifier_attrs};
use super::decl::function_head;
use super::error::SpikeError;
use super::postfix::{pop_block, push_block};
use super::stmt::{block_body, skip_element, stmt_list};
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, emit_now, expect_insert, ident_text, ident_tok,
    kind_is, peek_if, peek_kind, peek_map, separated1, skip_to_match, terminator,
};
use super::types::committed_type;
use crate::ast::{ClassDef, Expr, FunctionDef, InterfaceDef, InterfaceMember, Stmt, StmtKind};
use crate::lexer::{Token, TokenKind};
use crate::parser::chumsky::tokens::BlockKind;
use chumsky::prelude::*;

pub(crate) fn function_decl_stmt<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let body_block = peek_kind(&TokenKind::LBrace)
        .ignore_then(push_block(BlockKind::Function))
        .ignore_then(block_body(ctx, stmt_b.clone()))
        .then_ignore(pop_block())
        .map(|(stmts, close)| (Some(stmts), Some(close)));
    let body_semi = kind_is(&TokenKind::Semi)
        .ignore_then(empty::<_, super::tokens::SpikeExtra>().to((None, None)));
    let body_newline = peek_if("newline", |t| t.newline_before)
        .ignore_then(empty::<_, super::tokens::SpikeExtra>().to((None, None)));
    // At EOF the reference stays silent here (only the enclosing
    // unclosed blocks report rightbrace). The feeding slice excludes
    // the trailing Eof token, so EOF is peek-absence here.
    let body_eof =
        custom::<_, &[Token], (Option<Vec<Stmt>>, Option<crate::lexer::Span>), SpikeExtra>(|inp| {
            match peek_map(inp, |t| t.kind.clone()) {
                None | Some(TokenKind::Eof) => Ok((None, None)),
                Some(_) => Err(SpikeError::expecting(
                    SimpleSpan::from(cursor_index(inp)..cursor_index(inp)),
                    "leftbrace",
                )),
            }
        });
    // Missing brace mid-file: record the diagnostic, then skip to
    // the statement terminator so following members still parse
    // without re-reporting the skipped statement.
    let body_missing =
        custom::<_, &[Token], (Option<Vec<Stmt>>, Option<crate::lexer::Span>), SpikeExtra>(|inp| {
            let idx = cursor_index(inp);
            emit_now(
                inp,
                SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    "Syntax error: missing left brace ({) before the function body.".to_string(),
                ),
            );
            let _ = skip_to_match(inp, &TokenKind::Semi);
            Ok((None, None))
        });
    let body = choice_bp![
        body_block.boxed(),
        body_semi.boxed(),
        body_newline.boxed(),
        body_eof.boxed(),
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
            Stmt::new(StmtKind::Function(FunctionDef {
                id: crate::ast::UNNUMBERED_NODE,
                attrs: crate::ast::Attrs::default(),
                metadata: Vec::new(),
                name: head.name,
                name_span: head.name_span,
                sig: head.sig,
                body,
                close_span,
                is_getter: head.getter,
                is_setter: head.setter,
                span: tok.span,
            }))
        })
        .boxed()
}

pub(crate) fn class_stmt<'a>(ctx: &Ctx, _expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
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
                Stmt::new(StmtKind::Class(ClassDef {
                    id: crate::ast::UNNUMBERED_NODE,
                    attrs: crate::ast::Attrs::default(),
                    metadata: Vec::new(),
                    name: ident_text(&name_tok),
                    name_span: Some(name_tok.span),
                    base,
                    interfaces: interfaces.unwrap_or_default(),
                    members,
                    span: tok.span,
                }))
            },
        )
        .boxed()
}

pub(crate) fn interface_stmt<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let init_block = peek_kind(&TokenKind::LBrace)
        .ignore_then(block_body(ctx, stmt_b.clone()))
        .map(|(stmts, _close)| InterfaceMember::Init(stmts));
    let method = attrs_parser(ctx, expr.clone())
        .then(qualifier_attrs(ctx))
        .then(kind_is(&TokenKind::KwFunction))
        .then(function_head(ctx, expr.clone(), false))
        .then_ignore(terminator(ctx))
        .map(|parts| {
            let ((((attrs, metadata), quals), _fn_tok), head) = parts;
            let mut combined = attrs;
            combined.extend_words(quals);
            if head.getter {
                combined.push_word(flex_ids::Symbol::intern("get"));
            } else if head.setter {
                combined.push_word(flex_ids::Symbol::intern("set"));
            }
            InterfaceMember::Method {
                attrs: combined,
                metadata,
                name: head.name,
                name_span: head.name_span,
                sig: Box::new(head.sig),
            }
        });
    // Java interface bodies are general `parseBlock` directives
    // (`Parser.java:3519`, `:4193`): non-signature starts (labels, var
    // declarations, expression statements) route through the same
    // statement/directive machinery class bodies use, wrapped as an
    // initializer member (mirrors master's `iface.rs`).
    let other_member = stmt_b
        .clone()
        .map(|stmt| Some(InterfaceMember::Init(vec![stmt])))
        .boxed();
    let member = choice_bp![
        init_block.map(Some).boxed(),
        method.map(Some).boxed(),
        other_member,
    ];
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
            Stmt::new(StmtKind::Interface(InterfaceDef {
                id: crate::ast::UNNUMBERED_NODE,
                attrs: crate::ast::Attrs::default(),
                metadata: Vec::new(),
                name: ident_text(&name_tok),
                name_span: Some(name_tok.span),
                bases: bases.unwrap_or_default(),
                members,
                span: tok.span,
            }))
        })
        .boxed()
}
