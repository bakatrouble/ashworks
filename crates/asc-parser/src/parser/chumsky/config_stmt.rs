//! Spike config-namespace productions (mirrors the hand parser's
//! `define_parse.rs` helpers): `ns::name { … }` blocks,
//! `ns::name <definition>` directive attributes, and object/array
//! config-attribute prefixes. Any config namespace works (`CONFIG`
//! always, plus define-listed and in-source `config namespace`
//! names — `Parser.java:953-958`, `:6161`).

use super::error::SpikeError;
use super::stmt::block_body;
use super::tokens::{
    BP, Ctx, SpikeExtra, SpikeState, cursor_index, ident_tok, kind_is, state_ctx, take_next, tok_at,
};
use crate::ast::{Stmt, StmtKind};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

/// Is `ns` a config namespace in this parse (define-listed,
/// `CONFIG`, or declared in-source)?
pub(crate) fn is_config_ns(state: &SpikeState, ns: &str) -> bool {
    state.defines.is_config_ns(ns) || state.extra_config_ns.iter().any(|n| n.as_str() == ns)
}

fn ident_of(tok: &Token) -> Option<flex_ids::Symbol> {
    match &tok.kind {
        TokenKind::Ident(s) => Some(*s),
        _ => None,
    }
}

/// `ns::name` (+ the name token index) at `idx`, when `ns` is a
/// config namespace and the name is an identifier.
pub(crate) fn config_ref_at(ctx: &Ctx, idx: usize, state: &SpikeState) -> Option<(String, String)> {
    let ns = ident_of(tok_at(ctx, idx))?;
    if !is_config_ns(state, ns.as_str()) {
        return None;
    }
    if !matches!(tok_at(ctx, idx + 1).kind, TokenKind::ColonColon) {
        return None;
    }
    let name = ident_of(tok_at(ctx, idx + 2))?;
    Some((ns.to_string(), name.to_string()))
}

/// The folded define splice for `CONFIG`-style `ns::name`, if any
/// (the define table keys are `(namespace, name)` text pairs).
pub(crate) fn config_splice(
    state: &SpikeState,
    ns: flex_ids::Symbol,
    name: flex_ids::Symbol,
) -> Option<crate::parser::define_parse::define_eval::DefineSplice> {
    state
        .defines
        .splices
        .get(&(ns.to_string(), name.to_string()))
        .cloned()
}

/// Tokens that can start an array element expression after a
/// config-attribute prefix (continuations like `.`/`[`/`(` bind
/// to the config value instead — mirrors the hand `parse_array`).
pub(crate) fn starts_array_expr(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Ident(_)
            | TokenKind::Number(_)
            | TokenKind::Str(_)
            | TokenKind::Regex { .. }
            | TokenKind::Xml { .. }
            | TokenKind::KwTrue
            | TokenKind::KwFalse
            | TokenKind::KwNull
            | TokenKind::KwThis
            | TokenKind::KwSuper
            | TokenKind::KwFunction
            | TokenKind::KwNew
            | TokenKind::KwVoid
            | TokenKind::KwTypeof
            | TokenKind::KwDelete
            | TokenKind::Minus
            | TokenKind::Plus
            | TokenKind::Bang
            | TokenKind::Tilde
            | TokenKind::PlusPlus
            | TokenKind::MinusMinus
            | TokenKind::LBrace
    )
}

fn access_at(idx: usize, name: &str) -> SpikeError {
    SpikeError::at(
        SimpleSpan::from(idx..idx),
        format!("Access of undefined property {name}."),
    )
}

/// `ns::name { … }` conditional block (mirrors
/// `parse_config_block_stmt`): the body is always parsed; only a
/// folded boolean `false` drops it.
pub(crate) fn config_block_stmt<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let cfg = ident_tok();
    cfg.then_ignore(kind_is(&TokenKind::ColonColon))
        .then(ident_tok())
        .then(block_body(ctx, stmt_b))
        .validate(|((ns_tok, name_tok), (body, _close)), extra, emit| {
            let ns = super::tokens::ident_text(&ns_tok);
            let name = super::tokens::ident_text(&name_tok);
            let include = crate::parser::define_parse::config_attr_include(
                &extra.state().defines,
                ns.as_str(),
                name.as_str(),
            );
            match include {
                Some(true) => Stmt::new(StmtKind::Block(body)),
                Some(false) => Stmt::new(StmtKind::Empty),
                None => {
                    let name_idx = extra.span().start.saturating_add(2);
                    emit.emit(access_at(name_idx, &name));
                    Stmt::new(StmtKind::Empty)
                }
            }
        })
        .boxed()
}

/// Definition starters (or attribute keywords/metadata) that make
/// a preceding `ns::name` a directive attribute.
pub(crate) fn is_directive_tail(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::KwVar
            | TokenKind::KwConst
            | TokenKind::KwFunction
            | TokenKind::KwClass
            | TokenKind::KwInterface
            | TokenKind::KwNamespace
            | TokenKind::KwImport
            | TokenKind::KwUse
            | TokenKind::KwInclude
            | TokenKind::KwPublic
            | TokenKind::KwPrivate
            | TokenKind::KwProtected
            | TokenKind::KwInternal
            | TokenKind::KwStatic
            | TokenKind::KwFinal
            | TokenKind::KwOverride
            | TokenKind::KwDynamic
            | TokenKind::KwNative
            | TokenKind::Star
            | TokenKind::LBracket
    )
}

/// `ns::name <definition>` directive attribute (mirrors
/// `parse_config_directive_stmt`): consumes the prefix, parses
/// the following declaration through the statement handle, and
/// drops it when the folded value is boolean `false`.
pub(crate) fn config_directive_stmt(stmt_b: BP<'_, Stmt>) -> BP<'_, Stmt> {
    custom::<_, &[Token], Stmt, SpikeExtra>(move |inp| {
        let ctx2 = state_ctx(inp.state()).clone();
        let idx = cursor_index(inp);
        let Some((ns, name)) = config_ref_at(&ctx2, idx, inp.state()) else {
            return Err(SpikeError::expecting(
                SimpleSpan::from(idx..idx),
                "identifier",
            ));
        };
        if !is_directive_tail(&tok_at(&ctx2, idx + 3).kind) {
            return Err(SpikeError::expecting(
                SimpleSpan::from(idx..idx),
                "identifier",
            ));
        }
        take_next(inp);
        take_next(inp);
        take_next(inp);
        let include = if let Some(v) =
            crate::parser::define_parse::config_attr_include(&inp.state().defines, &ns, &name)
        {
            v
        } else {
            inp.state().config_errors.push(access_at(idx + 2, &name));
            true
        };
        let stmt = inp.parse(stmt_b.clone())?;
        Ok(if include {
            stmt
        } else {
            Stmt::new(StmtKind::Empty)
        })
    })
    .boxed()
}

/// Object/array config-attribute prefix at the cursor (mirrors
/// `Parser::config_arg_prefix`): when `ns::name` plus a starter
/// token follows, consumes the prefix and returns the inclusion
/// verdict for source index `index` (0 always includes — the
/// reference loop starts at `i > 0`). Returns `true` when no
/// prefix is present.
pub(crate) fn take_config_arg_prefix<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], SpikeExtra>,
    index: usize,
    starter: fn(&TokenKind) -> bool,
) -> bool {
    if !inp.state().pending.is_empty() {
        return true;
    }
    let ctx2 = state_ctx(inp.state()).clone();
    let idx = cursor_index(inp);
    let Some((ns, name)) = config_ref_at(&ctx2, idx, inp.state()) else {
        return true;
    };
    if !starter(&tok_at(&ctx2, idx + 3).kind) {
        return true;
    }
    take_next(inp);
    take_next(inp);
    take_next(inp);
    let verdict = crate::parser::define_parse::config_arg_include(&inp.state().defines, &ns, &name);
    if index == 0 {
        if verdict.is_none()
            && !inp
                .state()
                .defines
                .splices
                .contains_key(&(ns.clone(), name.clone()))
        {
            inp.state().config_errors.push(access_at(idx + 2, &name));
        }
        return true;
    }
    if let Some(v) = verdict {
        v
    } else {
        inp.state().config_errors.push(access_at(idx + 2, &name));
        true
    }
}
