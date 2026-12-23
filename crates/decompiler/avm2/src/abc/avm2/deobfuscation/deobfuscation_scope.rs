// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DeobfuscationScope.java`
//! (flash/abc/avm2/deobfuscation/DeobfuscationScope.java:24-28).

/// Deobfuscation scope (Java `DeobfuscationScope`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeobfuscationScope {
    /// Java `METHOD`.
    Method,
    /// Java `CLASS`.
    Class,
    /// Java `SWF`.
    Swf,
}

impl DeobfuscationScope {
    /// Enum name (Java `name()`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Method => "METHOD",
            Self::Class => "CLASS",
            Self::Swf => "SWF",
        }
    }
}
