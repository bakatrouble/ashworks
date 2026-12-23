//! Spike program-level grammar (mirrors the hand parser’s
//! `program.rs`): `package` blocks, whole-unit parsing, stray
//! top-level `}` handling, and the `stmt_or_decl` attribute
//! wrapper (attrs + config-namespace + qualifier attrs + dispatch
//! with attribute filling and the definition-keyword error).

use super::attrs::{attrs_parser, qualifier_attrs};
use super::error::SpikeError;
use super::postfix::{pop_block, push_block};
use super::simple::namespace_definition;
use super::stmt::{declaration_dispatch, recoverable, skip_element, statement_dispatch, stmt_list};
use super::tokens::{
    BP, Ctx, choice_bp, expect_insert, kind_is, peek_if, peek_kind, tok_at, token_if,
};
use super::types::dotted_name;
use crate::ast::{Attrs, Expr, Package, PackageItem, Program, Stmt, StmtKind};
use crate::diag::AscCode;
use crate::lexer::TokenKind;
use crate::parser::chumsky::tokens::BlockKind;
use chumsky::prelude::*;

/// Trailing stray `}` tokens at top level (production reports
/// `extra characters found after end of program.` at the first
/// one when no earlier error was recorded. The driver suppresses this
/// diagnostic if an earlier lexical or parser error was recorded.
pub(crate) fn trailing_rbraces<'a>() -> BP<'a, Vec<super::tokens::Tok<'a>>> {
    kind_is(&TokenKind::RBrace)
        .repeated()
        .collect::<Vec<_>>()
        .validate(|toks: Vec<super::tokens::Tok<'_>>, extra, emit| {
            if !toks.is_empty() {
                let mut span = extra.span();
                span.end = span.start;
                emit.emit(SpikeError::at(
                    span,
                    "Syntax error: extra characters found after end of program.".to_string(),
                ));
            }
            toks
        })
        .boxed()
}

/// `package [name] { … }` (mirrors `parse_package`).
pub(crate) fn package_parser<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Package> {
    let name = choice_bp![
        peek_kind(&TokenKind::LBrace)
            .ignore_then(empty::<_, super::tokens::SpikeExtra>().to(None))
            .boxed(),
        dotted_name(ctx)
            .map(|(segments, _dot, _span)| {
                let joined: Vec<&str> = segments.iter().map(|s| s.as_str()).collect();
                Some(ash_ids::Symbol::intern(&joined.join(".")))
            })
            .boxed(),
    ];
    kind_is(&TokenKind::KwPackage)
        .then(name)
        .then_ignore(expect_insert(ctx, TokenKind::LBrace))
        .then_ignore(push_block(BlockKind::Package))
        .then(stmt_list(ctx, stmt_b, &[TokenKind::RBrace]))
        .then_ignore(pop_block())
        .then(expect_insert(ctx, TokenKind::RBrace))
        .map(|parts| {
            let (((tok, name), stmts), _close) = parts;
            Package {
                id: crate::ast::UNNUMBERED_NODE,
                name,
                items: stmts
                    .into_iter()
                    .map(|stmt| match stmt.kind {
                        StmtKind::Import(import) => PackageItem::Import(import),
                        other => PackageItem::Stmt(Box::new(Stmt::new(other))),
                    })
                    .collect(),
                span: tok.span,
            }
        })
        .boxed()
}

/// One top-level item: a package or a statement.
enum TopItem {
    Pkg(Box<Package>),
    Stmt(Box<Stmt>),
}

/// Whole compilation unit (mirrors `parse_program`): leading and
/// stray `package` blocks plus script statements, then stray `}`s.
pub(crate) fn unit_parser<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Program> {
    let top_item = choice_bp![
        package_parser(ctx, stmt_b.clone())
            .map(|pkg| TopItem::Pkg(Box::new(pkg)))
            .boxed(),
        recoverable(ctx, stmt_b)
            .map(|stmt| TopItem::Stmt(Box::new(stmt)))
            .boxed(),
    ];
    let guard = peek_if("statement", |t| !matches!(t.kind, TokenKind::RBrace));
    let items = guard.ignore_then(top_item).repeated().collect::<Vec<_>>();
    items
        .then(trailing_rbraces())
        .map_with(
            |(items, _trailing): (Vec<TopItem>, Vec<super::tokens::Tok<'_>>), extra| {
                let start_idx = extra.span().start;
                let mut packages = Vec::new();
                let mut statements = Vec::new();
                for item in items {
                    match item {
                        TopItem::Pkg(pkg) => packages.push(*pkg),
                        TopItem::Stmt(stmt) => statements.push(*stmt),
                    }
                }
                Program {
                    id: crate::ast::UNNUMBERED_NODE,
                    packages,
                    statements,
                    span: tok_at(super::tokens::state_ctx(extra.state()), start_idx).span,
                }
            },
        )
        .boxed()
}

/// Dispatch result before attribute filling.
enum Dispatched {
    Config(Stmt),
    Normal(Vec<ash_ids::Symbol>, Stmt),
}

/// Parsed attribute prefix plus the dispatched item and its start index.
type AttrPrefix = (Attrs, Vec<crate::ast::MetaData>);
type DispatchedParts = (AttrPrefix, (Dispatched, usize));

/// Fill collected attributes and metadata into the declaration
/// variants that carry them (mirrors production threading both through
/// `parse_stmt_or_decl_with_attrs`).
fn fill_attrs(stmt: Stmt, attrs: Attrs, metadata: Vec<crate::ast::MetaData>) -> Stmt {
    match stmt.kind {
        StmtKind::Var(mut def) => {
            def.attrs = attrs;
            def.metadata = metadata;
            Stmt::new(StmtKind::Var(def))
        }
        StmtKind::Function(mut def) => {
            def.attrs = attrs;
            def.metadata = metadata;
            Stmt::new(StmtKind::Function(def))
        }
        StmtKind::Class(mut def) => {
            def.attrs = attrs;
            def.metadata = metadata;
            Stmt::new(StmtKind::Class(def))
        }
        StmtKind::Interface(mut def) => {
            def.attrs = attrs;
            def.metadata = metadata;
            Stmt::new(StmtKind::Interface(def))
        }
        StmtKind::NamespaceDef {
            name,
            name_span,
            value,
            is_config,
            span,
            ..
        } => Stmt::new(StmtKind::NamespaceDef {
            attrs,
            metadata,
            name,
            name_span,
            value,
            is_config,
            span,
        }),
        other => Stmt::new(other),
    }
}

fn accepts_attrs(stmt: &Stmt) -> bool {
    matches!(
        &stmt.kind,
        StmtKind::Var(_)
            | StmtKind::Function(_)
            | StmtKind::Class(_)
            | StmtKind::Interface(_)
            | StmtKind::NamespaceDef { .. }
            | StmtKind::Import(_)
            | StmtKind::Include(_)
            | StmtKind::DefaultXmlNamespace(_)
    )
}

/// `config namespace …` alternative (mirrors the spelling check in
/// `parse_stmt_or_decl`, before qualifier attributes).
fn config_alt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    token_if(
        "config",
        |t| matches!(&t.kind, TokenKind::Ident(s) if *s == "config"),
    )
    .then_ignore(peek_kind(&TokenKind::KwNamespace))
    .then_ignore(kind_is(&TokenKind::KwNamespace))
    .ignore_then(namespace_definition(ctx, expr, true))
    .boxed()
}

/// Definition-keyword starters (the `parse_stmt_or_decl_with_attrs`
/// arms) for the attribute-path fallback guard.
fn is_definition_starter(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::KwClass
            | TokenKind::KwInterface
            | TokenKind::KwFunction
            | TokenKind::KwVar
            | TokenKind::KwConst
            | TokenKind::KwNamespace
            | TokenKind::KwDefault
            | TokenKind::KwImport
            | TokenKind::KwInclude
    )
}

/// Emit the definition-keyword diagnostic when attrs precede a
/// non-definition statement, then fill attrs into the declaration
/// (mirrors the tail of `parse_stmt_or_decl`).
fn finish_dispatched<'a>(parser: BP<'a, DispatchedParts>, _ctx: &Ctx) -> BP<'a, Stmt> {
    parser
        .validate(
            move |parts: DispatchedParts,
                  extra,
                  emit| {
            let ((attrs, _metadata), (dispatched, start_idx)) = &parts;
            if let Dispatched::Normal(quals, stmt) = dispatched
                && (!attrs.is_empty() || !quals.is_empty())
                && !accepts_attrs(stmt)
            {
                    // Java reports the FIRST attribute and the
                    // `directiveString` right after it (captured before
                    // `parseAttributeList` swallows any following names):
                    // for a keyword attribute that is the first qualifier
                    // token; for a user-namespace attribute it is the
                    // statement starter itself.
                    let first = attrs
                        .first_word()
                        .or_else(|| quals.first().copied())
                        .map_or_else(String::new, |s| s.as_str().to_string());
                    let stmt_idx = start_idx.saturating_add(quals.len());
                    let src = super::tokens::state_ctx(extra.state()).src.clone();
                    let stmt_tok = tok_at(super::tokens::state_ctx(extra.state()), stmt_idx);
                    // Java captures `directiveString` (the token right after
                    // the first attribute) before `parseAttributeList`
                    // swallows the rest of the qualifier chain.
                    let not = if attrs.is_empty() {
                        quals.get(1).copied()
                    } else {
                        quals.first().copied()
                    }
                    .map_or_else(
                        || stmt_tok.kind.reference_found(&src),
                        |s| s.as_str().to_string(),
                    );
                    // Java's `*` attribute reports at the mark after the
                    // identifier it swallows (`Parser.java:4341`, `:4370`).
                    let error_idx = if first == "*" && matches!(stmt_tok.kind, TokenKind::Ident(_)) {
                        stmt_idx.saturating_add(1)
                    } else {
                        stmt_idx
                    };
                    emit.emit(
                        SpikeError::at(
                            SimpleSpan::from(error_idx..error_idx),
                            format!(
                                "Syntax error: expected a definition keyword (such as function) after attribute {first}, not {not}."
                            ),
                        )
                        .with_code(AscCode::ExpectDefinitionKeywordAfterAttributes),
                    );
            }
            let _ = extra;
            parts
        })
        .map(|((attrs, metadata), (dispatched, _start))| {
            let (combined, stmt) = match dispatched {
                Dispatched::Config(stmt) => (attrs, stmt),
                Dispatched::Normal(quals, stmt) => {
                    let mut combined = attrs;
                    combined.extend_words(quals);
                    (combined, stmt)
                }
            };
            fill_attrs(stmt, combined, metadata)
        })
        .boxed()
}

/// Statement-or-declaration with attributes (mirrors
/// `Parser::parse_stmt_or_decl`): parse attrs, handle the
/// `config namespace` spelling, collect qualifier attrs, dispatch,
/// fill attrs into the declaration, and emit the
/// definition-keyword error when attrs precede a non-definition.
///
/// Two paths: when at least one attribute *keyword* was collected,
/// production commits to the definition arms — a non-definition
/// item there is the definition-keyword error at that token (its
/// would-be statement parse never runs, so no competing errors),
/// and the item is skipped to the next boundary like production
/// recovery. Otherwise (no keyword attrs, or qualifier attrs only)
/// the general statement dispatch runs with the same check applied
/// afterwards.
pub(crate) fn stmt_or_decl<'a>(
    ctx: &Ctx,
    expr: BP<'a, Expr>,
    noin: BP<'a, Expr>,
    stmt_b: BP<'a, Stmt>,
) -> BP<'a, Stmt> {
    let dispatched_with = |body: BP<'a, Stmt>| {
        choice_bp![
            config_alt(ctx, expr.clone())
                .map(Dispatched::Config)
                .boxed(),
            qualifier_attrs(ctx)
                .then(body)
                .map(|(quals, stmt)| Dispatched::Normal(quals, stmt))
                .boxed(),
        ]
        .map_with(|out, extra| (out, extra.span().start))
        .boxed()
    };
    // Attribute-keyword path: definition arms only, plus a fallback
    // that swallows a non-definition item to the next boundary and
    // yields the placeholder the definition check reports on. The
    // fallback guard keeps definition starters on the committed
    // (deeper-error) path, where a failed definition parse keeps
    // its own diagnostic through the outer recovery.
    let fallback = peek_if("statement", move |t| {
        !is_definition_starter(&t.kind) && !matches!(t.kind, TokenKind::RBrace)
    })
    .ignore_then(
        super::tokens::any_tok()
            .ignored()
            .then(skip_element(ctx).repeated().collect::<Vec<_>>())
            .to(Stmt::new(StmtKind::Error("Syntax error.".to_string()))),
    )
    .boxed();
    let decl_or_fallback = choice_bp![
        declaration_dispatch(ctx, expr.clone(), stmt_b.clone()),
        fallback,
    ];
    let state_is = |want: bool| {
        empty::<_, super::tokens::SpikeExtra>()
            .try_map_with(move |(), extra| {
                if extra.state().has_attrs == want {
                    Ok(())
                } else {
                    Err(SpikeError::text(extra.span(), String::new()))
                }
            })
            .boxed()
    };
    let body_plain = state_is(false)
        .ignore_then(dispatched_with(statement_dispatch(
            ctx,
            expr.clone(),
            noin,
            stmt_b,
        )))
        .boxed();
    let body_attrs = state_is(true)
        .ignore_then(dispatched_with(decl_or_fallback))
        .boxed();
    let parsed = attrs_parser(ctx, expr)
        .then(choice_bp![body_attrs, body_plain])
        .boxed();
    finish_dispatched(parsed, ctx)
}
