//! Parser: member-name productions (`parsePropertyIdentifierString`).

use super::{PResult, Parser};
use crate::lexer::{Token, TokenKind};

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
        if matches!(
            self.peek_kind(),
            TokenKind::Ident(_)
                | TokenKind::Star
                | TokenKind::KwGet
                | TokenKind::KwSet
                | TokenKind::KwDefault
                | TokenKind::KwNamespace
        ) {
            let t = self.bump();
            return Ok(match t.kind {
                TokenKind::Ident(s) => s,
                TokenKind::Star => "*".to_string(),
                TokenKind::KwGet => "get".to_string(),
                TokenKind::KwSet => "set".to_string(),
                TokenKind::KwDefault => "default".to_string(),
                TokenKind::KwNamespace => "namespace".to_string(),
                _ => unreachable!(),
            });
        }
        // Java `parsePropertyIdentifierString` → `parseIdentifierString`:
        // `kError_Parser_ExpectedToken` for the `identifier` class.
        let error = self.err(format!(
            "Syntax error: expecting identifier before {}.",
            self.peek_kind().reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        self.errors.push(error);
        match self.skip_to_match(&TokenKind::Ident(String::new())) {
            Some(Token {
                kind: TokenKind::Ident(s),
                ..
            }) => Ok(s),
            _ => Ok(String::new()),
        }
    }
}
