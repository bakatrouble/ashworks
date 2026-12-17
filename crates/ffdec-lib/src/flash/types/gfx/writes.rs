// SPDX-License-Identifier: LGPL-3.0-or-later
//! `write` halves of the GFx font types (Java
//! per-type `write(GFxOutputStream)`; citations
//! inline). `EdgeType.write` lives in
//! `edge_write`. Java mutates
//! `GlyphInfoType.globalOffset` during
//! `FontType.write`; the port computes offsets
//! locally and leaves the tag untouched
//! (documented deviation). `ContourType.write`
//! ignores the reference flag exactly like
//! upstream (edges are already expanded).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};

use super::contour_type::ContourType;
use super::font_info::FontInfo;
use super::font_type::FontType;
use super::gfx_output_stream::GfxOutputStream;
use super::glyph_idx::GlyphIdx;
use super::glyph_info_type::GlyphInfoType;
use super::glyph_type::GlyphType;
use super::kerning_pair_type::KerningPairType;
use super::tex_glyph::TexGlyph;

impl GlyphIdx {
    /// Writes GLYPHIDX (Java `write`,
    /// GLYPHIDX.java:46).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        sos.write_ui16(self.index_in_font);
        sos.write_ui16(self.index_in_texture);
    }
}

impl FontInfo {
    /// Writes FONTINFO (Java `write`,
    /// FONTINFO.java:51).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        sos.write_ui16(self.font_id);
        sos.write_ui16(i32::try_from(self.glyph_indices.len()).unwrap_or(i32::MAX));
        for index in &self.glyph_indices {
            index.write(sos);
        }
    }
}

impl TexGlyph {
    /// Writes TEXGLYPH (Java `write`,
    /// TEXGLYPH.java:62).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) -> SwfOutputResult<()> {
        sos.write_float(self.uv_bounds_left)?;
        sos.write_float(self.uv_bounds_top)?;
        sos.write_float(self.uv_bounds_right)?;
        sos.write_float(self.uv_bounds_bottom)?;
        sos.write_float(self.uv_origin_x)?;
        sos.write_float(self.uv_origin_y)
    }
}

impl GlyphInfoType {
    /// Writes GlyphInfoType (Java `write`,
    /// GlyphInfoType.java:50).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        self.write_with_offset(self.global_offset, sos);
    }

    /// Writes with an explicit global offset
    /// (the value `FontType.write` computes;
    /// Java mutates the field instead).
    pub fn write_with_offset(&self, global_offset: i64, sos: &mut GfxOutputStream<'_>) {
        sos.write_ui16(self.glyph_code);
        sos.write_si16(self.advance_x);
        sos.write_ui32(global_offset);
    }
}

impl KerningPairType {
    /// Writes KerningPairType (Java `write`,
    /// KerningPairType.java:50).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        sos.write_ui16(self.char1);
        sos.write_ui16(self.char2);
        sos.write_si16(self.advance);
    }
}

impl ContourType {
    /// Writes ContourType (Java `write`,
    /// ContourType.java:140; reference flag
    /// ignored upstream).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        sos.write_si15(self.move_to_x);
        sos.write_si15(self.move_to_y);
        sos.write_ui30(i32::try_from(self.edges.len()).unwrap_or(i32::MAX) << 1);
        for edge in &self.edges {
            edge.write(sos);
        }
    }
}

impl GlyphType {
    /// Writes GlyphType (Java `write`,
    /// GlyphType.java:112).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        for value in self.bounding_box {
            sos.write_si15(value);
        }
        sos.write_ui15(i32::try_from(self.contours.len()).unwrap_or(i32::MAX));
        for contour in &self.contours {
            contour.write(sos);
        }
    }
}

impl FontType {
    /// Writes FontType (Java `write`,
    /// FontType.java:110). Glyph-info global
    /// offsets are computed into a local table
    /// (Java mutates `glyphInfo.globalOffset`).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) -> SwfOutputResult<()> {
        // Java re-wraps: new GFxOutputStream(sos)
        // resets the position counter.
        let font_name_bytes = self.font_name.as_bytes().to_vec();
        sos.write_bytes(&font_name_bytes);
        sos.write_ui8(0);
        sos.write_ui16(self.flags);
        sos.write_ui16(self.nominal_size);
        sos.write_ui16(self.ascent);
        sos.write_ui16(self.descent);
        sos.write_ui16(self.leading);
        sos.write_ui32(i64::try_from(self.glyph_info.len()).unwrap_or(i64::MAX));
        let header_len = sos.get_pos() + 4;
        let mut scratch =
            SwfOutputStream::new(sos.get_mut().get_version(), sos.get_mut().get_charset());
        let mut offsets: Vec<i64> = Vec::with_capacity(self.glyphs.len());
        {
            let mut gsos = GfxOutputStream::new(&mut scratch);
            for glyph in &self.glyphs {
                offsets.push(header_len + gsos.get_pos());
                glyph.write(&mut gsos);
            }
        }
        let glyph_bytes = scratch.finish();
        sos.write_ui32(i64::try_from(glyph_bytes.len()).unwrap_or(i64::MAX));
        sos.write_bytes(&glyph_bytes);
        for (index, info) in self.glyph_info.iter().enumerate() {
            let offset = offsets.get(index).copied().unwrap_or(info.global_offset);
            info.write_with_offset(offset, sos);
        }
        sos.write_ui30(i32::try_from(self.kerning.len()).unwrap_or(i32::MAX));
        for pair in &self.kerning {
            pair.write(sos);
        }
        Ok(())
    }
}
