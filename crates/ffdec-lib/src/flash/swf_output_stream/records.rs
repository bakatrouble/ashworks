// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound/text/zone record writers of
//! `SWFOutputStream` (Java lines 1753-2313):
//! SOUNDINFO/ENVELOPE, TEXTRECORD/GLYPHENTRY,
//! morph records live in `styles`, KERNING/
//! LANG/ZONE records, zlib helpers, PIX int
//! forms, BITMAPDATA / ALPHABITMAPDATA pixel
//! writers, and TextFormatRecords.

use std::io::Write as _;

use crate::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use crate::flash::types::alpha_bitmap_data::AlphaBitmapData;
use crate::flash::types::bitmap_data::BitmapData;
use crate::flash::types::glyph_entry::GlyphEntry;
use crate::flash::types::kerning_record::KerningRecord;
use crate::flash::types::lang_code::LangCode;
use crate::flash::types::sound_envelope::SoundEnvelope;
use crate::flash::types::sound_info::SoundInfo;
use crate::flash::types::text_record::TextRecord;
use crate::flash::types::zone_data::ZoneData;
use crate::flash::types::zone_record::ZoneRecord;

use super::{SwfOutputException, SwfOutputResult, SwfOutputStream};

impl SwfOutputStream {
    /// Writes SOUNDINFO (Java `writeSOUNDINFO`,
    /// line 1753).
    pub fn write_sound_info(&mut self, value: &SoundInfo) -> SwfOutputResult<()> {
        self.write_ub(2, i64::from(value.reserved))?;
        self.write_ub(1, i32::from(value.sync_stop).into())?;
        self.write_ub(1, i32::from(value.sync_no_multiple).into())?;
        self.write_ub(1, i32::from(value.has_envelope).into())?;
        self.write_ub(1, i32::from(value.has_loops).into())?;
        self.write_ub(1, i32::from(value.has_out_point).into())?;
        self.write_ub(1, i32::from(value.has_in_point).into())?;
        if value.has_in_point {
            self.write_ui32(value.in_point)?;
        }
        if value.has_out_point {
            self.write_ui32(value.out_point)?;
        }
        if value.has_loops {
            self.write_ui16(value.loop_count)?;
        }
        if value.has_envelope {
            self.write_ui8(i32::try_from(value.envelope_records.len()).unwrap_or(i32::MAX))?;
            for envelope in &value.envelope_records {
                self.write_sound_envelope(envelope)?;
            }
        }
        Ok(())
    }

    /// Writes SOUNDENVELOPE (Java
    /// `writeSOUNDENVELOPE`, line 1784).
    pub fn write_sound_envelope(&mut self, value: &SoundEnvelope) -> SwfOutputResult<()> {
        self.write_ui32(value.pos44)?;
        self.write_ui16(value.left_level)?;
        self.write_ui16(value.right_level)
    }

    /// Writes TEXTRECORD (Java `writeTEXTRECORD`,
    /// line 1799).
    pub fn write_text_record(
        &mut self,
        value: &TextRecord,
        define_text_num: i32,
        glyph_bits: i32,
        advance_bits: i32,
    ) -> SwfOutputResult<()> {
        self.write_ub(1, 1)?;
        self.write_ub(3, 0)?;
        self.write_ub(1, i32::from(value.style_flags_has_font).into())?;
        self.write_ub(1, i32::from(value.style_flags_has_color).into())?;
        self.write_ub(1, i32::from(value.style_flags_has_y_offset).into())?;
        self.write_ub(1, i32::from(value.style_flags_has_x_offset).into())?;
        if value.style_flags_has_font {
            self.write_ui16(value.font_id)?;
        }
        if value.style_flags_has_color {
            if define_text_num == 2 {
                let color = value.text_color_a.unwrap_or_default();
                self.write_rgba(&color)?;
            } else {
                let color = value.text_color.unwrap_or_default();
                self.write_rgb(&color)?;
            }
        }
        if value.style_flags_has_x_offset {
            self.write_si16(value.x_offset)?;
        }
        if value.style_flags_has_y_offset {
            self.write_si16(value.y_offset)?;
        }
        if value.style_flags_has_font {
            self.write_ui16(value.text_height)?;
        }
        self.write_ui8(i32::try_from(value.glyph_entries.len()).unwrap_or(i32::MAX))?;
        for entry in &value.glyph_entries {
            self.write_glyph_entry(entry, glyph_bits, advance_bits)?;
        }
        self.align_byte();
        Ok(())
    }

    /// Writes GLYPHENTRY (Java `writeGLYPHENTRY`,
    /// line 1840).
    pub fn write_glyph_entry(
        &mut self,
        value: &GlyphEntry,
        glyph_bits: i32,
        advance_bits: i32,
    ) -> SwfOutputResult<()> {
        self.write_ub(glyph_bits, i64::from(value.glyph_index))?;
        self.write_sb(advance_bits, i64::from(value.glyph_advance))
    }

    /// Writes KERNINGRECORD (Java
    /// `writeKERNINGRECORD`, line 2040).
    pub fn write_kerning_record(
        &mut self,
        value: &KerningRecord,
        wide_codes: bool,
    ) -> SwfOutputResult<()> {
        if wide_codes {
            self.write_ui16(value.font_kerning_code1)?;
            self.write_ui16(value.font_kerning_code2)?;
        } else {
            self.write_ui8(value.font_kerning_code1)?;
            self.write_ui8(value.font_kerning_code2)?;
        }
        self.write_si16(value.font_kerning_adjustment)
    }

    /// Writes LANGCODE (Java `writeLANGCODE`,
    /// line 2057).
    pub fn write_lang_code(&mut self, value: &LangCode) -> SwfOutputResult<()> {
        self.write_ui8(value.language_code)
    }

    /// Writes ZONERECORD (Java `writeZONERECORD`,
    /// line 2067; reserved UB[6] written as 0 like
    /// upstream).
    pub fn write_zone_record(&mut self, value: &ZoneRecord) -> SwfOutputResult<()> {
        self.write_ui8(i32::try_from(value.zonedata.len()).unwrap_or(i32::MAX))?;
        for zone in &value.zonedata {
            self.write_zone_data(zone)?;
        }
        self.write_ub(6, 0)?;
        self.write_ub(1, i32::from(value.zone_mask_y).into())?;
        self.write_ub(1, i32::from(value.zone_mask_x).into())
    }

    /// Writes ZONEDATA (Java `writeZONEDATA`,
    /// line 2083).
    pub fn write_zone_data(&mut self, value: &ZoneData) -> SwfOutputResult<()> {
        self.write_float16(value.alignment_coordinate)?;
        self.write_float16(value.range)
    }

    /// Writes zlib-compressed bytes at
    /// BEST_COMPRESSION (Java `writeBytesZlib`,
    /// line 2094: `new Deflater(9)`).
    pub fn write_bytes_zlib(&mut self, data: &[u8]) -> SwfOutputResult<()> {
        let compressed = Self::compress_byte_array_inner(data)?;
        self.write_bytes(&compressed);
        Ok(())
    }

    fn compress_byte_array_inner(data: &[u8]) -> SwfOutputResult<Vec<u8>> {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(9));
        encoder
            .write_all(data)
            .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
        encoder
            .finish()
            .map_err(|ex| SwfOutputException::Message(ex.to_string()))
    }

    /// Compresses a byte array with zlib at
    /// BEST_COMPRESSION (Java static
    /// `compressByteArray`, line 2107).
    pub fn compress_byte_array(data: &[u8]) -> SwfOutputResult<Vec<u8>> {
        Self::compress_byte_array_inner(data)
    }

    /// Writes PIX24 struct (Java
    /// `writePIX24(PIX24)`, SWFOutputStream.java:2172-2177).
    pub fn write_pix24(
        &mut self,
        value: &crate::flash::types::pix24::Pix24,
    ) -> SwfOutputResult<()> {
        self.write_ui8(value.reserved)?;
        self.write_ui8(value.red)?;
        self.write_ui8(value.green)?;
        self.write_ui8(value.blue)
    }

    /// Writes PIX24 int (Java `writePIX24(int)`,
    /// line 2185).
    pub fn write_pix24_int(&mut self, value: i32) -> SwfOutputResult<()> {
        self.write_ui8((value >> 24) & 0xff)?;
        self.write_ui8((value >> 16) & 0xff)?;
        self.write_ui8((value >> 8) & 0xff)?;
        self.write_ui8(value & 0xff)
    }

    /// Writes PIX15 struct (Java
    /// `writePIX15(PIX15)`, SWFOutputStream.java:2198-2203).
    pub fn write_pix15(
        &mut self,
        value: &crate::flash::types::pix15::Pix15,
    ) -> SwfOutputResult<()> {
        self.write_ub(1, i64::from(value.reserved))?;
        self.write_ub(5, i64::from(value.red))?;
        self.write_ub(5, i64::from(value.green))?;
        self.write_ub(5, i64::from(value.blue))
    }

    /// Writes PIX15 int (Java `writePIX15(int)`,
    /// line 2211).
    pub fn write_pix15_int(&mut self, value: i32) -> SwfOutputResult<()> {
        self.write_ub(1, i64::from((value >> 24) & 0xff))?;
        self.write_ub(5, i64::from((value >> 19) & 0xff))?;
        self.write_ub(5, i64::from((value >> 11) & 0xff))?;
        self.write_ub(5, i64::from((value >> 3) & 0xff))
    }

    /// Writes BITMAPDATA pixels (Java
    /// `writeBITMAPDATA`, SWFOutputStream.java:2124-2147):
    /// rows pad to a 4-byte boundary with zero bytes.
    pub fn write_bitmap_data(
        &mut self,
        value: &BitmapData,
        bitmap_format: i32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> SwfOutputResult<()> {
        let mut data_len = 0i32;
        let mut pos = 0usize;
        for _y in 0..bitmap_height {
            for _x in 0..bitmap_width {
                if bitmap_format == DefineBitsLosslessTag::FORMAT_15BIT_RGB {
                    data_len += 2;
                    self.write_pix15_int(value.bitmap_pixel_data_pix15[pos])?;
                }
                if bitmap_format == DefineBitsLosslessTag::FORMAT_24BIT_RGB {
                    data_len += 4;
                    self.write_pix24_int(value.bitmap_pixel_data_pix24[pos])?;
                }
                pos += 1;
            }
            while data_len % 4 != 0 {
                data_len += 1;
                self.write_ui8(0)?;
            }
        }
        Ok(())
    }

    /// Writes ALPHABITMAPDATA pixels (Java
    /// `writeALPHABITMAPDATA`, SWFOutputStream.java:2156-2167).
    pub fn write_alpha_bitmap_data(
        &mut self,
        value: &AlphaBitmapData,
        _bitmap_format: i32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> SwfOutputResult<()> {
        let mut pos = 0usize;
        for _y in 0..bitmap_height {
            for _x in 0..bitmap_width {
                self.write_argb_int(value.bitmap_pixel_data[pos])?;
                pos += 1;
            }
        }
        Ok(())
    }

    /// Writes TextFormatRecord list + zero
    /// terminator (Java `writeTextFormatRecords`,
    /// line 2250).
    pub fn write_text_format_records(
        &mut self,
        records: &[crate::flash::types::text::format::text_format_record::TextFormatRecord],
    ) -> SwfOutputResult<()> {
        for record in records {
            self.write_text_format_record(record)?;
        }
        self.write_ui8(0)
    }

    /// Writes one TextFormatRecord (Java
    /// `writeTextFormatRecord`, line 2263; the
    /// End marker writes nothing upstream).
    pub fn write_text_format_record(
        &mut self,
        value: &crate::flash::types::text::format::text_format_record::TextFormatRecord,
    ) -> SwfOutputResult<()> {
        use crate::flash::types::text::format::control_text_format_record::ControlTextFormatRecord;
        use crate::flash::types::text::format::text_format_record::TextFormatRecord;
        match value {
            TextFormatRecord::Text(text_record) => {
                let bytes = text_record.text.as_bytes();
                self.write_ui8(i32::try_from(bytes.len()).unwrap_or(i32::MAX))?;
                for byte in bytes {
                    self.write_ui8(i32::from(*byte))?;
                    self.write_ui8(0)?;
                }
            }
            TextFormatRecord::Control(control) => {
                self.write_ui8(0x80 | control.record_type)?;
                match control.record_type {
                    ControlTextFormatRecord::TYPE_STYLE => {
                        self.write_ui8(control.style)?;
                    }
                    ControlTextFormatRecord::TYPE_FONT_ID => {
                        self.write_ui16(control.font_id)?;
                    }
                    ControlTextFormatRecord::TYPE_FONT_HEIGHT => {
                        self.write_ui16(control.font_height)?;
                    }
                    ControlTextFormatRecord::TYPE_COLOR => {
                        self.write_rgba(&control.color)?;
                    }
                    ControlTextFormatRecord::TYPE_SCRIPT => {
                        self.write_ui8(control.script)?;
                    }
                    ControlTextFormatRecord::TYPE_KERNING => {
                        self.write_si16(control.kerning)?;
                    }
                    ControlTextFormatRecord::TYPE_ALIGN => {
                        self.write_ui8(control.align)?;
                    }
                    ControlTextFormatRecord::TYPE_INDENT => {
                        self.write_si16(control.indent)?;
                    }
                    ControlTextFormatRecord::TYPE_LEFT_MARGIN => {
                        self.write_si16(control.left_margin)?;
                    }
                    ControlTextFormatRecord::TYPE_RIGHT_MARGIN => {
                        self.write_si16(control.right_margin)?;
                    }
                    ControlTextFormatRecord::TYPE_LINE_SPACE => {
                        self.write_si16(control.line_space)?;
                    }
                    _ => {}
                }
            }
            TextFormatRecord::End(_) => {}
        }
        Ok(())
    }
}
