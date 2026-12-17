// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.importers.amf.ParsedSymbol`.
//!
//! Deviation: Java `value` is an untyped `Object`
//! (`String`/`Long`/`Double`/`null`); the port uses the
//! [`ParsedSymbolValue`] enum.

use std::fmt;

use super::symbol_group::SymbolGroup;
use super::symbol_type::SymbolType;

/// Lexed symbol payload (Java `ParsedSymbol.value`).
#[derive(Debug, Clone, PartialEq)]
pub enum ParsedSymbolValue {
    /// No value (Java `null`).
    None,
    /// Text payload (Java `String`).
    Text(String),
    /// Integer payload (Java `Long`).
    Int(i64),
    /// Double payload (Java `Double`).
    Double(f64),
}

impl fmt::Display for ParsedSymbolValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => Ok(()),
            Self::Text(text) => write!(f, "{text}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Double(value) => write!(f, "{value}"),
        }
    }
}

/// AMF parsed symbol (Java `ParsedSymbol`).
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSymbol {
    /// Symbol group (Java `group`).
    pub group: SymbolGroup,
    /// Symbol payload (Java `value`).
    pub value: ParsedSymbolValue,
    /// Symbol type (Java `type`).
    pub symbol_type: SymbolType,
}

impl ParsedSymbol {
    /// Constructs without value (Java `(SymbolGroup, SymbolType)`).
    #[must_use]
    pub const fn new(group: SymbolGroup, symbol_type: SymbolType) -> Self {
        Self {
            group,
            value: ParsedSymbolValue::None,
            symbol_type,
        }
    }

    /// Constructs with value (Java `(SymbolGroup, SymbolType, Object)`).
    #[must_use]
    pub fn with_value(
        group: SymbolGroup,
        symbol_type: SymbolType,
        value: ParsedSymbolValue,
    ) -> Self {
        Self {
            group,
            value,
            symbol_type,
        }
    }

    /// Whether the type matches any of `types` (Java
    /// `isType` over `SymbolType`/`SymbolGroup` arguments;
    /// the importer only passes types).
    #[must_use]
    pub fn is_type(&self, types: &[SymbolType]) -> bool {
        types.iter().any(|t| t == &self.symbol_type)
    }

    /// Whether the group matches (Java `isType` over
    /// `SymbolGroup` arguments).
    #[must_use]
    pub fn is_group(&self, group: SymbolGroup) -> bool {
        self.group == group
    }
}

impl fmt::Display for ParsedSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.group, self.symbol_type, self.value)
    }
}
