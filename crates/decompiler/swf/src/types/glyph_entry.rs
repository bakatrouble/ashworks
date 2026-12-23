// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.GLYPHENTRY`.

/// Glyph entry (Java `GLYPHENTRY`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlyphEntry {
    /// Glyph index (Java `glyphIndex`).
    pub glyph_index: i32,
    /// Glyph advance (Java `glyphAdvance`).
    pub glyph_advance: i32,
}
