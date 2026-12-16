//! Spike attribute parsers (mirrors the hand parser’s
//! `parse_attrs` / `parse_qualifier_attrs` / `check_attr` in
//! `program.rs`): attribute keywords validated against the
//! block-kind stack in parser state, `[...]` metadata skipped
//! (dropped, as production drops the parsed array), and
//! user-namespace qualifier attributes.

use super::error::SpikeError;
use super::tokens::{
    expect_insert, ident_text, ident_tok, kind_is, peek_map, tok_at, token_if, Ctx, SpikeExtra, BP,
};
use crate::ast::{Attrs, Expr};
use crate::lexer::{Token, TokenKind};
use crate::parser::program::BlockKind;
use chumsky::prelude::*;

/// `check_attr` message for one attribute at block-kind `top`
/// (mirrors `Parser::check_attr`; `None` is the top level).
#[must_use]
pub(crate) fn check_attr_message(name: &str, top: Option<BlockKind>) -> Option<&'static str> {
    let allowed = matches!(top, Some(BlockKind::Class | BlockKind::Interface));
    match name {
        _ if allowed => None,
        "private" => Some("The private attribute may be used only on class property definitions."),
        "protected" => {
            Some("The protected attribute can only be used on class property definitions.")
        }
        "static" => Some("The static attribute may be used only on definitions inside a class."),
        "internal" if !matches!(top, Some(BlockKind::Package) | None) => {
            Some("The internal attribute can only be used inside a package.")
        }
        "public" if !matches!(top, Some(BlockKind::Package)) => {
            Some("The public attribute can only be used inside a package.")
        }
        _ => None,
    }
}

/// `[...]` metadata parsed as an array literal and dropped
/// (mirrors production `parse_attrs` → `parse_array`, including
/// diagnostics inside the brackets).
fn metadata_array<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, ()> {
    kind_is(&TokenKind::LBracket)
        .then_ignore(empty::<_, SpikeExtra>().try_map_with(|(), extra| {
            extra.state().array_depth += 1;
            Ok(())
        }))
        .ignore_then(
            super::postfix::element_parser(ctx, expr)
                .separated_by(kind_is(&TokenKind::Comma))
                .allow_trailing()
                .collect::<Vec<_>>(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RBracket))
        .then_ignore(empty::<_, SpikeExtra>().try_map_with(|(), extra| {
            extra.state().array_depth -= 1;
            Ok(())
        }))
        .to(())
        .boxed()
}

/// Attribute keywords (each `check_attr`-validated at its own
/// position) plus dropped `[...]` metadata.
pub(crate) fn attrs_parser<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Attrs> {
    let attr_kw = token_if("attribute", |t| {
        matches!(
            t.kind,
            TokenKind::KwPublic
                | TokenKind::KwPrivate
                | TokenKind::KwProtected
                | TokenKind::KwInternal
                | TokenKind::KwStatic
                | TokenKind::KwFinal
                | TokenKind::KwOverride
                | TokenKind::KwDynamic
                | TokenKind::KwNative
        )
    })
    .validate(|tok, extra, emit| {
        let name = tok.kind.keyword_text().unwrap_or_default();
        if let Some(message) = check_attr_message(name, extra.state().blocks.last().copied()) {
            emit.emit(SpikeError::text(extra.span(), message.to_string()));
        }
        tok
    })
    .map(|t| ident_text(&t))
    .boxed();
    let metadata = metadata_array(ctx, expr).boxed();
    custom::<_, &[Token], Attrs, SpikeExtra>(move |inp| {
        let mut attrs = Vec::new();
        loop {
            let kind = peek_map(inp, |t| match t.kind {
                TokenKind::KwPublic
                | TokenKind::KwPrivate
                | TokenKind::KwProtected
                | TokenKind::KwInternal
                | TokenKind::KwStatic
                | TokenKind::KwFinal
                | TokenKind::KwOverride
                | TokenKind::KwDynamic
                | TokenKind::KwNative => 1_u8,
                TokenKind::LBracket => 2,
                _ => 0,
            })
            .unwrap_or(0);
            match kind {
                1 => attrs.push(inp.parse(attr_kw.clone())?),
                2 => {
                    inp.parse(metadata.clone())?;
                }
                _ => break,
            }
        }
        inp.state().has_attrs = !attrs.is_empty();
        Ok(attrs)
    })
    .boxed()
}

/// User-namespace qualifier attributes: an identifier directly
/// before a definition keyword (mirrors `parse_qualifier_attrs`).
/// The lookahead is checked against the token context with the
/// failure anchored at the identifier itself: anchoring a peek
/// error at the *following* token would win furthest-error merging
/// over the real committed failure that follows (for example
/// `expecting function before garbage` in an interface body).
pub(crate) fn qualifier_attrs<'a>(_ctx: &Ctx) -> BP<'a, Attrs> {
    let peek_def = empty::<_, SpikeExtra>().try_map_with(move |(), extra| {
        let idx = extra.span().start;
        let ctx = super::tokens::state_ctx(extra.state());
        let cur = tok_at(ctx, idx);
        let next = tok_at(ctx, idx + 1);
        let qualifies = matches!(cur.kind, TokenKind::Ident(_))
            && matches!(
                next.kind,
                TokenKind::KwClass
                    | TokenKind::KwFunction
                    | TokenKind::KwVar
                    | TokenKind::KwConst
                    | TokenKind::KwNamespace
                    | TokenKind::KwInterface
            );
        if qualifies {
            Ok(())
        } else {
            Err(SpikeError::expecting(extra.span(), "identifier"))
        }
    });
    let qualifier = peek_def.ignore_then(ident_tok());
    qualifier
        .repeated()
        .collect::<Vec<_>>()
        .map(|toks| toks.iter().map(|t| ident_text(t)).collect())
        .boxed()
}
