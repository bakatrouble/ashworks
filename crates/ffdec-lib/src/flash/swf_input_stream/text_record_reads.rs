// SPDX-License-Identifier: LGPL-3.0-or-later
//! TEXTRECORD/GLYPHENTRY readers of
//! `SWFInputStream` (layout split of the text
//! readers): `readGLYPHENTRY` / `readTEXTRECORD`
//! ported statement-for-statement.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::glyph_entry::GlyphEntry;
use crate::flash::types::text_record::TextRecord;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads one GLYPHENTRY (Java `readGLYPHENTRY`).
    pub fn read_glyph_entry(
        &mut self,
        glyph_bits: i32,
        advance_bits: i32,
    ) -> Result<GlyphEntry, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB glyph index long"
        )]
        let glyph_index = self.read_ub(glyph_bits)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the SB glyph advance long"
        )]
        let glyph_advance = self.read_sb(advance_bits)? as i32;
        Ok(GlyphEntry {
            glyph_index,
            glyph_advance,
        })
    }

    /// Reads one TEXTRECORD (Java `readTEXTRECORD`);
    /// `None` is the final record marker.
    pub fn read_text_record(
        &mut self,
        define_text_num: i32,
        glyph_bits: i32,
        advance_bits: i32,
    ) -> Result<Option<TextRecord>, EndOfStreamException> {
        let first = self.read_ub(1)?;
        let _reserved = self.read_ub(3)?;
        let style_flags_has_font = self.read_ub(1)? == 1;
        let style_flags_has_color = self.read_ub(1)? == 1;
        let style_flags_has_y_offset = self.read_ub(1)? == 1;
        let style_flags_has_x_offset = self.read_ub(1)? == 1;
        if !style_flags_has_font
            && !style_flags_has_color
            && !style_flags_has_y_offset
            && !style_flags_has_x_offset
            && first == 0
        {
            return Ok(None);
        }
        let mut ret = TextRecord {
            style_flags_has_font,
            style_flags_has_color,
            style_flags_has_y_offset,
            style_flags_has_x_offset,
            ..TextRecord::default()
        };
        if style_flags_has_font {
            ret.font_id = self.read_ui16()?;
        }
        if style_flags_has_color {
            if define_text_num == 2 {
                ret.text_color_a = Some(self.read_rgba()?);
            } else {
                ret.text_color = Some(self.read_rgb()?);
            }
        }
        if style_flags_has_x_offset {
            ret.x_offset = self.read_si16()?;
        }
        if style_flags_has_y_offset {
            ret.y_offset = self.read_si16()?;
        }
        if style_flags_has_font {
            ret.text_height = self.read_ui16()?;
        }
        let glyph_count = self.read_ui8()?;
        let mut glyph_entries: Vec<GlyphEntry> = Vec::new();
        for _ in 0..glyph_count.max(0) {
            glyph_entries.push(self.read_glyph_entry(glyph_bits, advance_bits)?);
        }
        ret.glyph_entries = glyph_entries;
        self.align_byte();
        Ok(Some(ret))
    }

    /// Reads TEXTRECORDs until the final marker
    /// (Java `StaticTextTag.readData` loop).
    pub fn read_text_record_list(
        &mut self,
        define_text_num: i32,
        glyph_bits: i32,
        advance_bits: i32,
    ) -> Result<Vec<TextRecord>, EndOfStreamException> {
        let mut ret: Vec<TextRecord> = Vec::new();
        while let Some(record) = self.read_text_record(define_text_num, glyph_bits, advance_bits)? {
            ret.push(record);
        }
        Ok(ret)
    }
}
