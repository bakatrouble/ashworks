// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DeobfuscationLevel.java`.

/// Deobfuscation level (Java
/// `DeobfuscationLevel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeobfuscationLevel {
    /// Remove dead code (Java
    /// `LEVEL_REMOVE_DEAD_CODE`, level 1).
    RemoveDeadCode,
    /// Remove traps (Java
    /// `LEVEL_REMOVE_TRAPS`, level 2).
    RemoveTraps,
}

impl DeobfuscationLevel {
    /// Level number (Java `getLevel`).
    #[must_use]
    pub const fn level(&self) -> i32 {
        match self {
            Self::RemoveDeadCode => 1,
            Self::RemoveTraps => 2,
        }
    }

    /// CLI value names (port extension for the
    /// `ffdec --deobfuscate[=level]` flag; Java
    /// has no name parser).
    #[must_use]
    pub fn from_cli_name(name: &str) -> Option<Self> {
        match name {
            "remove-dead-code" => Some(Self::RemoveDeadCode),
            "remove-traps" => Some(Self::RemoveTraps),
            _ => None,
        }
    }

    /// By level number (Java `getByLevel`;
    /// `None` = Java `null`).
    #[must_use]
    pub const fn by_level(level: i32) -> Option<Self> {
        match level {
            1 => Some(Self::RemoveDeadCode),
            2 => Some(Self::RemoveTraps),
            _ => None,
        }
    }
}
