// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.importers.amf.SymbolType`.

use std::fmt;

/// Parsed symbol type (Java enum `SymbolType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolType {
    /// Null keyword.
    Null,
    /// Undefined keyword.
    Undefined,
    /// False keyword.
    False,
    /// True keyword.
    True,
    /// `{`.
    CurlyOpen,
    /// `}`.
    CurlyClose,
    /// `[`.
    BracketOpen,
    /// `]`.
    BracketClose,
    /// `,`.
    Comma,
    /// `:`.
    Colon,
    /// Unknown keyword.
    Unknown,
    /// `#identifier` reference.
    Reference,
    /// Identifier.
    Identifier,
    /// Integer literal.
    Integer,
    /// String literal.
    String,
    /// Double literal.
    Double,
    /// End of file.
    Eof,
}

impl SymbolType {
    /// Java enum constant name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Null => "NULL",
            Self::Undefined => "UNDEFINED",
            Self::False => "FALSE",
            Self::True => "TRUE",
            Self::CurlyOpen => "CURLY_OPEN",
            Self::CurlyClose => "CURLY_CLOSE",
            Self::BracketOpen => "BRACKET_OPEN",
            Self::BracketClose => "BRACKET_CLOSE",
            Self::Comma => "COMMA",
            Self::Colon => "COLON",
            Self::Unknown => "UNKNOWN",
            Self::Reference => "REFERENCE",
            Self::Identifier => "IDENTIFIER",
            Self::Integer => "INTEGER",
            Self::String => "STRING",
            Self::Double => "DOUBLE",
            Self::Eof => "EOF",
        }
    }
}

impl fmt::Display for SymbolType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}
