// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.FONTINFO`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use super::glyph_idx::GlyphIdx;

/// GFX font info (Java `FONTINFO`).
#[derive(Debug, Clone, Default)]
pub struct FontInfo {
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Glyph indices (Java `glyphIndices`).
    pub glyph_indices: Vec<GlyphIdx>,
}

impl FontInfo {
    /// From a stream (Java `FONTINFO(GFxInputStream)`:
    /// fontId UI16, numGlyphs UI16, GLYPHIDX list).
    pub fn from_stream(sis: &mut SwfInputStream<'_>) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let num_glyphs = sis.read_ui16()?;
        let mut glyph_indices: Vec<GlyphIdx> = Vec::new();
        for _ in 0..num_glyphs.max(0) {
            glyph_indices.push(GlyphIdx::from_stream(sis)?);
        }
        Ok(Self {
            font_id,
            glyph_indices,
        })
    }
}
