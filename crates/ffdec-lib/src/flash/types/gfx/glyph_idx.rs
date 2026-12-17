// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.GLYPHIDX`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

/// Glyph index pair (Java `GLYPHIDX`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlyphIdx {
    /// Index in font (Java `indexInFont`).
    pub index_in_font: i32,
    /// Index in texture (Java `indexInTexture`).
    pub index_in_texture: i32,
}

impl GlyphIdx {
    /// Constructs from components (Java
    /// `(int, int)` constructor).
    #[must_use]
    pub const fn new(index_in_font: i32, index_in_texture: i32) -> Self {
        Self {
            index_in_font,
            index_in_texture,
        }
    }

    /// From a stream (Java `GLYPHIDX(GFxInputStream)`:
    /// two UI16s).
    pub fn from_stream(sis: &mut SwfInputStream<'_>) -> Result<Self, EndOfStreamException> {
        Ok(Self {
            index_in_font: sis.read_ui16()?,
            index_in_texture: sis.read_ui16()?,
        })
    }
}
