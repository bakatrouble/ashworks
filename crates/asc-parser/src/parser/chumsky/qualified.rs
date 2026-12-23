//! Qualified/member tail helpers shared by primary and postfix
//! expressions (split from `primary` for the layout cap).

use super::tokens::{
    BP, Ctx, choice_bp, expect_insert, is_member_name, kind_is, member_name, peek_kind, token_if,
};
use crate::ast::{Expr, ExprKind, Qualified};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

/// Symbol of a member-name token (mirrors `parse_member_name`).
pub(crate) fn member_text(tok: &Token) -> ash_ids::Symbol {
    match &tok.kind {
        TokenKind::Ident(s) => *s,
        TokenKind::Star => ash_ids::Symbol::intern("*"),
        other => ash_ids::Symbol::intern(other.keyword_text().unwrap_or_default()),
    }
}

/// Qualified tail after `::` or `@`: `[expr]` or a member name.
/// The qualifier (if any) is filled in by the caller.
pub(crate) fn qualified_name_suffix<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    is_attr: bool,
) -> BP<'a, Qualified> {
    let computed = kind_is(&TokenKind::LBracket)
        .ignore_then(self_expr.clone())
        .then_ignore(expect_insert(ctx, TokenKind::RBracket))
        .map(move |idx| Qualified {
            qualifier: None,
            name: None,
            computed: Some(Box::new(idx)),
            is_attr,
        });
    let named = member_name(ctx).map(move |name| Qualified {
        qualifier: None,
        name: Some(name),
        computed: None,
        is_attr,
    });
    choice_bp![computed.boxed(), named.boxed(),]
}

/// `@…` qualified tail (mirrors `parse_at_qualified`): additionally
/// accepts the `ns::name` / `ns::[expr]` forms where the qualifier is
/// a standalone identifier expression.
pub(crate) fn at_qualified_name<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Qualified> {
    let ns_name = token_if("identifier", is_member_name).map_with({
        move |tok, extra| {
            Expr::new(
                ExprKind::Ident(member_text(&tok)),
                super::tokens::thru_extra(extra, tok.span),
            )
        }
    });
    let ns_form = ns_name
        .then_ignore(peek_kind(&TokenKind::ColonColon))
        .then_ignore(kind_is(&TokenKind::ColonColon))
        .then(qualified_name_suffix(ctx, self_expr.clone(), true))
        .map(|(qualifier, mut tail)| {
            tail.qualifier = Some(Box::new(qualifier));
            tail
        });
    choice_bp![ns_form.boxed(), qualified_name_suffix(ctx, self_expr, true),]
}
