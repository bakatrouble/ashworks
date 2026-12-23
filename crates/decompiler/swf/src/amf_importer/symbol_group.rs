// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.importers.amf.SymbolGroup`.

use std::fmt;

/// Parsed symbol group (Java enum `SymbolGroup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolGroup {
    /// Operator.
    Operator,
    /// Keyword.
    Keyword,
    /// String literal.
    String,
    /// Comment.
    Comment,
    /// Identifier.
    Identifier,
    /// Integer literal.
    Integer,
    /// Double literal.
    Double,
    /// End of file.
    Eof,
    /// Global constant (null/undefined).
    GlobalConst,
    /// Unknown.
    Unknown,
}

impl SymbolGroup {
    /// Java enum constant name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Operator => "OPERATOR",
            Self::Keyword => "KEYWORD",
            Self::String => "STRING",
            Self::Comment => "COMMENT",
            Self::Identifier => "IDENTIFIER",
            Self::Integer => "INTEGER",
            Self::Double => "DOUBLE",
            Self::Eof => "EOF",
            Self::GlobalConst => "GLOBALCONST",
            Self::Unknown => "UNKNOWN",
        }
    }
}

impl fmt::Display for SymbolGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}
