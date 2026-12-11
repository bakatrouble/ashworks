//! Parser: member-name productions (`parsePropertyIdentifierString`).

use super::{PResult, ParseError, Parser};
use crate::lexer::TokenKind;

impl Parser {
    /// `true` for tokens that can start a member name (`parsePropertyIdentifierString`:
    /// identifier, `*`, `default`, `get`, `set`, `namespace`).
    pub(crate) fn is_name_start(&self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Ident(_)
                | TokenKind::Star
                | TokenKind::KwGet
                | TokenKind::KwSet
                | TokenKind::KwDefault
                | TokenKind::KwNamespace
        )
    }

    /// A member name after `.` / `..` (mirrors `parsePropertyIdentifierString`).
    pub(crate) fn parse_member_name(&mut self) -> PResult<String> {
        let t = self.bump();
        match &t.kind {
            TokenKind::Ident(s) => Ok(s.clone()),
            TokenKind::Star => Ok("*".to_string()),
            TokenKind::KwGet => Ok("get".to_string()),
            TokenKind::KwSet => Ok("set".to_string()),
            TokenKind::KwDefault => Ok("default".to_string()),
            TokenKind::KwNamespace => Ok("namespace".to_string()),
            other => Err(ParseError {
                offset: t.span.offset,
                line: t.span.line,
                column: t.span.column,
                message: format!(
                    "Syntax error: expecting identifier before {}.",
                    other.reference_found()
                ),
            }),
        }
    }
}
