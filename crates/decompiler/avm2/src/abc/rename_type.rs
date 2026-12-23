// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `RenameType.java` (flash/abc/RenameType.java:19-28).

/// Identifier rename strategy (Java `RenameType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameType {
    /// Java `TYPENUMBER`.
    TypeNumber,
    /// Java `RANDOMWORD`.
    RandomWord,
}

impl RenameType {
    /// Enum name (Java `name()`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TypeNumber => "TYPENUMBER",
            Self::RandomWord => "RANDOMWORD",
        }
    }
}
