// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.FontTextureInfo`
//! (TEXGLYPH/FONTINFO lists read inline — the
//! upstream `GFxInputStream` sub-streams parse
//! the same bytes sequentially here).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::gfx::font_info::FontInfo;
use crate::flash::types::gfx::tex_glyph::TexGlyph;

use super::super::tag::Tag;

/// FontTextureInfo GFX tag (Java `FontTextureInfo`).
#[derive(Debug, Clone)]
pub struct FontTextureInfo {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Texture id (Java `textureID`).
    pub texture_id: i32,
    /// Id type (Java `idType`).
    pub id_type: i32,
    /// Texture format (Java `textureFormat`).
    pub texture_format: i32,
    /// File name (Java `fileName`, netstring).
    pub file_name: String,
    /// Texture width (Java `textureWidth`).
    pub texture_width: i32,
    /// Texture height (Java `textureHeight`).
    pub texture_height: i32,
    /// Pad pixels (Java `padPixels`, UI8).
    pub pad_pixels: i32,
    /// Nominal glyph size (Java `nominalGlyphSz`).
    pub nominal_glyph_sz: i32,
    /// Texture glyphs (Java `texGlyphs`).
    pub tex_glyphs: Vec<TexGlyph>,
    /// Fonts (Java `fonts`).
    pub fonts: Vec<FontInfo>,
}

impl FontTextureInfo {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1002;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "FontTextureInfo";

    /// Fresh tag (Java `(SWF)` constructor defaults;
    /// `fileName` starts empty upstream).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            texture_id: 0,
            id_type: 0,
            texture_format: 0,
            file_name: String::new(),
            texture_width: 0,
            texture_height: 0,
            pad_pixels: 0,
            nominal_glyph_sz: 0,
            tex_glyphs: Vec::new(),
            fonts: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let texture_id = sis.read_ui16()?;
        let id_type = sis.read_ui16()?;
        let texture_format = sis.read_ui16()?;
        let file_name = sis.read_net_string()?;
        let texture_width = sis.read_ui16()?;
        let texture_height = sis.read_ui16()?;
        let pad_pixels = sis.read_ui8()?;
        let nominal_glyph_sz = sis.read_ui16()?;
        let num_tex_glyphs = sis.read_ui16()?;
        let mut tex_glyphs: Vec<TexGlyph> = Vec::new();
        for _ in 0..num_tex_glyphs.max(0) {
            tex_glyphs.push(TexGlyph::from_stream(sis)?);
        }
        let num_fonts = sis.read_ui16()?;
        let mut fonts: Vec<FontInfo> = Vec::new();
        for _ in 0..num_fonts.max(0) {
            fonts.push(FontInfo::from_stream(sis)?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            texture_id,
            id_type,
            texture_format,
            file_name,
            texture_width,
            texture_height,
            pad_pixels,
            nominal_glyph_sz,
            tex_glyphs,
            fonts,
        })
    }
}

impl Default for FontTextureInfo {
    fn default() -> Self {
        Self::new()
    }
}
