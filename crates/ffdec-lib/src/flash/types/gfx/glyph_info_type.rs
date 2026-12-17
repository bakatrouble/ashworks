// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.GlyphInfoType`
//! (parse side; `write` deferred with GFx
//! serialization).

use crate::flash::end_of_stream_exception::EndOfStreamException;

use super::gfx_input_stream::GFxInputStream;

/// Glyph metadata record (Java
/// `GlyphInfoType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphInfoType {
    /// Glyph code (Java `glyphCode`).
    pub glyph_code: i32,
    /// Advance X (Java `advanceX`).
    pub advance_x: i32,
    /// Offset from the font start (Java
    /// `globalOffset`).
    pub global_offset: i64,
}

impl GlyphInfoType {
    /// Constructs from stream (Java `(sis)`
    /// constructor).
    pub fn from_data(sis: &mut GFxInputStream) -> Result<Self, EndOfStreamException> {
        Ok(Self {
            glyph_code: sis.read_ui16()?,
            advance_x: sis.read_si16()?,
            global_offset: sis.read_ui32()?,
        })
    }
}
