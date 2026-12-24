// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (parse) of
//! `com.jpexs.decompiler.flash.types.gfx.FontType`
//! (`write` deferred with GFx serialization;
//! dump levels dropped like elsewhere).

use crate::end_of_stream_exception::EndOfStreamException;
use crate::types::shape::Shape;

use super::gfx_input_stream::GFxInputStream;
use super::glyph_info_type::GlyphInfoType;
use super::glyph_type::GlyphType;
use super::kerning_pair_type::KerningPairType;

/// Italic font flag (Java `FF_Italic`).
pub const FF_ITALIC: i32 = 0x0001;
/// Bold font flag (Java `FF_Bold`).
pub const FF_BOLD: i32 = 0x0002;

/// A GFx compacted font (Java `FontType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontType {
    /// Font name (Java `fontName`).
    pub font_name: String,
    /// Flags (Java `flags`; `FF_Italic`/`FF_Bold`).
    pub flags: i32,
    /// Nominal size (Java `nominalSize`).
    pub nominal_size: i32,
    /// Ascent (Java `ascent`).
    pub ascent: i32,
    /// Descent (Java `descent`).
    pub descent: i32,
    /// Leading (Java `leading`).
    pub leading: i32,
    /// Glyphs (Java `glyphs`).
    pub glyphs: Vec<GlyphType>,
    /// Glyph metadata (Java `glyphInfo`).
    pub glyph_info: Vec<GlyphInfoType>,
    /// Kerning pairs (Java `kerning`).
    pub kerning: Vec<KerningPairType>,
}

impl Default for FontType {
    fn default() -> Self {
        Self {
            font_name: String::from("New font"),
            flags: 0,
            nominal_size: 0,
            ascent: 0,
            descent: 0,
            leading: 0,
            glyphs: Vec::new(),
            glyph_info: Vec::new(),
            kerning: Vec::new(),
        }
    }
}

impl FontType {
    /// Constructs from stream (Java `(sis)`
    /// constructor: header, glyph-info table,
    /// kerning table, then glyphs seeked by
    /// their global offsets).
    pub fn from_data(sis: &mut GFxInputStream) -> Result<Self, EndOfStreamException> {
        let offset = sis.get_pos();
        let font_name = sis.read_string()?;
        let flags = sis.read_ui16()?;
        let nominal_size = sis.read_ui16()?;
        let ascent = sis.read_si16()?;
        let descent = sis.read_si16()?;
        let leading = sis.read_si16()?;
        let num_glyphs = sis.read_ui32()?;
        let glyph_bytes_len = sis.read_ui32()?;
        if glyph_bytes_len > 0 {
            let skip = usize::try_from(glyph_bytes_len).unwrap_or(usize::MAX);
            sis.skip_bytes(skip)?;
        }

        let num_glyphs = usize::try_from(num_glyphs).unwrap_or(0);
        let mut glyph_info: Vec<GlyphInfoType> =
            Vec::with_capacity(num_glyphs.min(usize::try_from(sis.available()).unwrap_or(0)));
        for _ in 0..num_glyphs {
            glyph_info.push(GlyphInfoType::from_data(sis)?);
        }

        let kerning_table_size = sis.read_ui30()?;
        let kerning_count = usize::try_from(kerning_table_size).unwrap_or(0);
        let mut kerning: Vec<KerningPairType> =
            Vec::with_capacity(kerning_count.min(usize::try_from(sis.available()).unwrap_or(0)));
        for _ in 0..kerning_count {
            kerning.push(KerningPairType::from_data(sis)?);
        }

        let pos = sis.get_pos();
        let mut glyphs: Vec<GlyphType> = Vec::with_capacity(glyph_info.len());
        for info in &glyph_info {
            sis.set_pos(info.global_offset + offset);
            glyphs.push(GlyphType::from_data(sis, offset)?);
        }
        sis.set_pos(pos);

        Ok(Self {
            font_name,
            flags,
            nominal_size,
            ascent,
            descent,
            leading,
            glyphs,
            glyph_info,
            kerning,
        })
    }

    /// Glyph shapes (Java `getGlyphShapes`).
    #[must_use]
    pub fn get_glyph_shapes(&self) -> Vec<Shape> {
        self.glyphs.iter().map(GlyphType::to_shape).collect()
    }
}
