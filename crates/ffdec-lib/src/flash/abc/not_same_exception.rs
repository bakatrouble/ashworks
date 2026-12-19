// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `NotSameException.java`
//! (flash/abc/NotSameException.java:21-36; Java
//! `RuntimeException`). The hex formatting inlines
//! `Helper.formatHex` (Helper.java:571-579:
//! unsigned lowercase hex, zero-padded to width).

/// Stream-position mismatch (Java `NotSameException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotSameException {
    /// Mismatch position (Java constructor `pos`).
    pub pos: i64,
    /// Rendered message.
    pub message: String,
}

impl NotSameException {
    /// Constructs at a position (Java constructor).
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java casts the long position to int before hex formatting"
    )]
    pub fn new(pos: i64) -> Self {
        // Java casts to int first: Helper.formatHex((int) pos, 8).
        let value = pos as i32;
        #[expect(
            clippy::cast_sign_loss,
            reason = "Java Integer.toHexString renders two's-complement unsigned hex"
        )]
        let hex = format!("{:x}", value as u32);
        let padded = if hex.len() < 8 {
            format!("{}{}", "0".repeat(8 - hex.len()), hex)
        } else {
            hex
        };
        Self {
            pos,
            message: format!("Streams are not the same at pos {padded}"),
        }
    }
}

impl std::fmt::Display for NotSameException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for NotSameException {}
