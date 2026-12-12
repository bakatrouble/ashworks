//! Spike program-level grammar (mirrors the hand parser’s
//! `program.rs`): `package` blocks, whole-unit parsing, stray
//! top-level `}` handling, and the `stmt_or_decl` attribute
//! wrapper (attrs + config-namespace + qualifier attrs + dispatch
//! with attribute filling and the definition-keyword error).

use super::attrs::{attrs_parser, qualifier_attrs};
use super::error::SpikeError;
use super::postfix::{pop_block, push_block};
use super::simple::namespace_body;
use super::stmt::{decl_body, recoverable, skip_element, stmt_body, stmt_list};
use super::tokens::{
    choice_dyn, expect_insert, kind_is, peek_if, peek_kind, tok_at, token_if, Ctx, BP,
};
use super::types::dotted_name;
use crate::ast::{Attrs, Expr, Package, PackageItem, Program, Stmt};
use crate::lexer::{Token, TokenKind};
use crate::parser::program::BlockKind;
use chumsky::prelude::*;

/// Trailing stray `}` tokens at top level (production reports
/// `extra characters found after end of program.` at the first
/// one when no earlier error was recorded; the spike cannot
/// observe the global error count in a combinator, so it always
/// reports — at most one extra trailing diagnostic).
pub(crate) fn trailing_rbraces<'a>() -> BP<'a, Vec<Token>> {
    kind_is(&TokenKind::RBrace)
        .repeated()
        .collect::<Vec<_>>()
        .validate(|toks: Vec<Token>, extra, emit| {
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
    let name = choice_dyn(vec![
        peek_kind(&TokenKind::LBrace)
            .ignore_then(empty::<_, super::tokens::SpikeExtra>().to(None))
            .boxed(),
        dotted_name(ctx)
            .map(|(path, _dot, _span)| Some(path))
            .boxed(),
    ]);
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
                name,
                items: stmts
                    .into_iter()
                    .map(|stmt| match stmt {
                        Stmt::Import(import) => PackageItem::Import(import),
                        other => PackageItem::Stmt(Box::new(other)),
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
    let top_item = choice_dyn(vec![
        package_parser(ctx, stmt_b.clone())
            .map(|pkg| TopItem::Pkg(Box::new(pkg)))
            .boxed(),
        recoverable(ctx, stmt_b)
            .map(|stmt| TopItem::Stmt(Box::new(stmt)))
            .boxed(),
    ]);
    let guard = peek_if("statement", |t| !matches!(t.kind, TokenKind::RBrace));
    let items = guard.ignore_then(top_item).repeated().collect::<Vec<_>>();
    items
        .then(trailing_rbraces())
        .map_with({
            let ctx = ctx.clone();
            move |(items, _trailing): (Vec<TopItem>, Vec<Token>), extra| {
                let mut packages = Vec::new();
                let mut statements = Vec::new();
                for item in items {
                    match item {
                        TopItem::Pkg(pkg) => packages.push(*pkg),
                        TopItem::Stmt(stmt) => statements.push(*stmt),
                    }
                }
                Program {
                    packages,
                    statements,
                    span: tok_at(&ctx, extra.span().start).span,
                }
            }
        })
        .boxed()
}

/// Dispatch result before attribute filling.
enum Dispatched {
    Config(Stmt),
    Normal(Attrs, Stmt),
}

/// Fill collected attributes into the declaration variants that
/// carry them (mirrors production threading `attrs` through
/// `parse_stmt_or_decl_with_attrs`).
fn fill_attrs(stmt: Stmt, attrs: Attrs) -> Stmt {
    match stmt {
        Stmt::Var(mut def) => {
            def.attrs = attrs;
            Stmt::Var(def)
        }
        Stmt::Function(mut def) => {
            def.attrs = attrs;
            Stmt::Function(def)
        }
        Stmt::Class(mut def) => {
            def.attrs = attrs;
            Stmt::Class(def)
        }
        Stmt::Interface(mut def) => {
            def.attrs = attrs;
            Stmt::Interface(def)
        }
        Stmt::NamespaceDef {
            name,
            value,
            is_config,
            span,
            ..
        } => Stmt::NamespaceDef {
            attrs,
            name,
            value,
            is_config,
            span,
        },
        other => other,
    }
}

fn accepts_attrs(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::Var(_)
            | Stmt::Function(_)
            | Stmt::Class(_)
            | Stmt::Interface(_)
            | Stmt::NamespaceDef { .. }
            | Stmt::Import(_)
            | Stmt::Include(_)
            | Stmt::DefaultXmlNamespace(_)
    )
}

/// `config namespace …` alternative (mirrors the spelling check in
/// `parse_stmt_or_decl`, before qualifier attributes).
fn config_alt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    token_if(
        "config",
        |t| matches!(&t.kind, TokenKind::Ident(s) if s == "config"),
    )
    .then_ignore(peek_kind(&TokenKind::KwNamespace))
    .then_ignore(kind_is(&TokenKind::KwNamespace))
    .ignore_then(namespace_body(ctx, expr, true))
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
fn finish_dispatched<'a>(parser: BP<'a, (Attrs, (Dispatched, usize))>, ctx: &Ctx) -> BP<'a, Stmt> {
    let lookup = ctx.clone();
    parser
        .validate(move |parts: (Attrs, (Dispatched, usize)), extra, emit| {
            let (attrs, (dispatched, start_idx)) = &parts;
            if let Dispatched::Normal(quals, stmt) = dispatched {
                if (!attrs.is_empty() || !quals.is_empty()) && !accepts_attrs(stmt) {
                    let last = quals
                        .last()
                        .or_else(|| attrs.last())
                        .cloned()
                        .unwrap_or_default();
                    let found = tok_at(&lookup, *start_idx);
                    emit.emit(SpikeError {
                        start: *start_idx,
                        end: *start_idx,
                        message: format!(
                            "Syntax error: expected a definition keyword (such as function) after attribute {last}, not {}.",
                            found.kind.reference_found()
                        ),
                    });
                }
            }
            let _ = extra;
            parts
        })
        .map(|(attrs, (dispatched, _start))| {
            let (combined, stmt) = match dispatched {
                Dispatched::Config(stmt) => (attrs, stmt),
                Dispatched::Normal(mut quals, stmt) => {
                    let mut combined = attrs;
                    combined.append(&mut quals);
                    (combined, stmt)
                }
            };
            fill_attrs(stmt, combined)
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
        choice_dyn(vec![
            config_alt(ctx, expr.clone())
                .map(Dispatched::Config)
                .boxed(),
            qualifier_attrs(ctx)
                .then(body)
                .map(|(quals, stmt)| Dispatched::Normal(quals, stmt))
                .boxed(),
        ])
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
        any::<_, super::tokens::SpikeExtra>()
            .ignored()
            .then(skip_element(ctx).repeated().collect::<Vec<_>>())
            .to(Stmt::Error("Syntax error.".to_string())),
    )
    .boxed();
    let decl_or_fallback = choice_dyn(vec![decl_body(ctx, expr.clone(), stmt_b.clone()), fallback]);
    let attrs_nonempty: BP<'a, Attrs> =
        attrs_parser(ctx, expr.clone())
            .try_map_with(|attrs: Attrs, extra| {
                if attrs.is_empty() {
                    Err(SpikeError::at(
                        extra.span(),
                        "Syntax error: expected a definition keyword (such as function) after attribute."
                            .to_string(),
                    ))
                } else {
                    Ok(attrs)
                }
            })
            .boxed();
    let with_attrs = finish_dispatched(
        attrs_nonempty
            .then(dispatched_with(decl_or_fallback))
            .boxed(),
        ctx,
    );
    let plain = finish_dispatched(
        attrs_parser(ctx, expr.clone())
            .then(dispatched_with(stmt_body(ctx, expr.clone(), noin, stmt_b)))
            .boxed(),
        ctx,
    );
    choice_dyn(vec![with_attrs, plain])
}
