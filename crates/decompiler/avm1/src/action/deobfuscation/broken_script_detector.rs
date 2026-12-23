// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/deobfuscation/BrokenScriptDetector.java`:
//! flags decompiled output still containing the
//! `§§` placeholder marker.

/// Detects broken decompilation output (Java
/// `BrokenScriptDetector`).
pub struct BrokenScriptDetector;

impl BrokenScriptDetector {
    /// Constructs the detector (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Whether the code contains the `§§`
    /// placeholder (Java `codeIsBroken`).
    #[must_use]
    pub fn code_is_broken(&self, code: &str) -> bool {
        code.contains("\u{00a7}\u{00a7}")
    }
}

impl Default for BrokenScriptDetector {
    fn default() -> Self {
        Self::new()
    }
}
