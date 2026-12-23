// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: DefineFont family (Java
//! per-tag writers; citations inline), split
//! from `text_font` for the layout limit.
//! DefineFont2/3 `checkWideParameters`
//! (DefineFont2Tag.java:232) applies to
//! effective local flags (see
//! `effective_wide_flags`).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_font_tag::DefineFontTag;
use crate::flash::tags::define_font2_tag::DefineFont2Tag;
use crate::flash::tags::define_font3_tag::DefineFont3Tag;
use crate::flash::tags::define_font4_tag::DefineFont4Tag;
use crate::flash::types::kerning_record::KerningRecord;
use crate::flash::types::lang_code::LangCode;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape::Shape;

/// DefineFont2/3 flag bits (layout/shift-jis/small/ansi/
/// wide-offsets/wide-codes/italic/bold/stripped).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Font23Flags(u16);

impl Font23Flags {
    const HAS_LAYOUT: Self = Self(1 << 0);
    const SHIFT_JIS: Self = Self(1 << 1);
    const SMALL_TEXT: Self = Self(1 << 2);
    const ANSI: Self = Self(1 << 3);
    const WIDE_OFFSETS: Self = Self(1 << 4);
    const WIDE_CODES: Self = Self(1 << 5);
    const ITALIC: Self = Self(1 << 6);
    const BOLD: Self = Self(1 << 7);
    const STRIPPED: Self = Self(1 << 8);

    const fn bit(on: bool, flag: Self) -> Self {
        if on { flag } else { Self(0) }
    }

    fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for Font23Flags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// DefineFontTag.getData (:130).
pub fn write_define_font(tag: &DefineFontTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    if tag.stripped_shapes {
        sos.write_ui16(i32::try_from(tag.glyph_shape_table.len()).unwrap_or(i32::MAX) * 2)?;
        sos.write_ui16(0)?;
        return Ok(());
    }
    let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
    let mut offsets: Vec<i64> = Vec::new();
    let base = i64::try_from(tag.glyph_shape_table.len()).unwrap_or(0) * 2;
    for shape in &tag.glyph_shape_table {
        offsets.push(base + scratch.get_pos());
        scratch.write_shape(shape, 1)?;
    }
    for offset in offsets {
        sos.write_ui16(i32::try_from(offset).unwrap_or(i32::MAX))?;
    }
    let glyph_data = scratch.finish();
    sos.write_bytes(&glyph_data);
    Ok(())
}

/// Effective wide flags (Java
/// `checkWideParameters`, DefineFont2Tag.java:232):
/// narrow offsets that overflow UI16 promote to
/// wide, as do codes over UI8. Java mutates the
/// tag; the port computes locally.
fn effective_wide_flags(
    wide_offsets: bool,
    wide_codes: bool,
    glyphs: &[Shape],
    codes: &[i32],
    version: i32,
    charset: &str,
) -> (bool, bool) {
    let mut wide_offsets = wide_offsets;
    if !wide_offsets {
        let mut scratch = SwfOutputStream::new(version, charset);
        let count = i64::try_from(glyphs.len()).unwrap_or(0);
        let mut_overflow = false;
        let mut pos = 0i64;
        for glyph in glyphs {
            let offset = (count + 1) * 2 + pos;
            if offset > 0xffff {
                wide_offsets = true;
                break;
            }
            if scratch.write_shape(glyph, 1).is_err() {
                break;
            }
            pos = scratch.get_pos();
        }
        if !wide_offsets && !mut_overflow && !glyphs.is_empty() {
            let offset = (count + 1) * 2 + pos;
            if offset > 0xffff {
                wide_offsets = true;
            }
        }
    }
    let wide_codes = wide_codes || codes.iter().any(|code| *code > 0xff);
    (wide_offsets, wide_codes)
}

/// Read-only inputs of [`write_font23_body`].
struct WriteFont23BodyInputs<'a> {
    pub font_id: i32,
    pub flags: Font23Flags,
    pub language_code: LangCode,
    pub font_name: &'a str,
    pub glyphs: &'a [Shape],
    pub codes: &'a [i32],
    pub ascent: i32,
    pub descent: i32,
}

/// Mutable outputs of [`write_font23_body`].
struct WriteFont23BodyOutputs<'a> {
    pub sos: &'a mut SwfOutputStream,
}

/// Glyph-staging phase of [`write_font23_body`]: renders
/// each glyph into a scratch stream and records offsets.
fn stage_glyph_data(
    version: i32,
    charset: &str,
    glyphs: &[Shape],
    stripped: bool,
) -> SwfOutputResult<(Vec<u8>, Vec<i64>)> {
    let mut glyph_data: Vec<u8> = Vec::new();
    let mut offsets: Vec<i64> = Vec::new();
    if !stripped {
        let mut scratch = SwfOutputStream::new(version, charset);
        for glyph in glyphs {
            offsets.push(scratch.get_pos());
            scratch.write_shape(glyph, 1)?;
        }
        glyph_data = scratch.finish();
    }
    Ok((glyph_data, offsets))
}

fn write_font23_record(
    leading: i32,
    advances: &[i32],
    bounds_table: &[Rect],
    kerning: &[KerningRecord],
    inputs: &WriteFont23BodyInputs<'_>,
    outputs: &mut WriteFont23BodyOutputs<'_>,
) -> SwfOutputResult<()> {
    let font_id = inputs.font_id;
    let flags = inputs.flags;
    let language_code = inputs.language_code;
    let font_name = inputs.font_name;
    let glyphs = inputs.glyphs;
    let codes = inputs.codes;
    let ascent = inputs.ascent;
    let descent = inputs.descent;
    let sos = &mut *outputs.sos;
    // DefineFont2Tag.getData (:281) /
    // DefineFont3Tag.getData (:270), shared body.
    let has_layout = flags.contains(Font23Flags::HAS_LAYOUT);
    let shift_jis = flags.contains(Font23Flags::SHIFT_JIS);
    let small_text = flags.contains(Font23Flags::SMALL_TEXT);
    let ansi = flags.contains(Font23Flags::ANSI);
    let wide_offsets_flag = flags.contains(Font23Flags::WIDE_OFFSETS);
    let wide_codes_flag = flags.contains(Font23Flags::WIDE_CODES);
    let italic = flags.contains(Font23Flags::ITALIC);
    let bold = flags.contains(Font23Flags::BOLD);
    let stripped = flags.contains(Font23Flags::STRIPPED);
    let (wide_offsets, wide_codes) = effective_wide_flags(
        wide_offsets_flag,
        wide_codes_flag,
        glyphs,
        codes,
        sos.get_version(),
        sos.get_charset(),
    );
    let (glyph_data, offsets) =
        stage_glyph_data(sos.get_version(), sos.get_charset(), glyphs, stripped)?;
    sos.write_ui16(font_id)?;
    sos.write_ub(1, i32::from(has_layout).into())?;
    sos.write_ub(1, i32::from(shift_jis).into())?;
    sos.write_ub(1, i32::from(small_text).into())?;
    sos.write_ub(1, i32::from(ansi).into())?;
    sos.write_ub(1, i32::from(wide_offsets).into())?;
    sos.write_ub(1, i32::from(wide_codes).into())?;
    sos.write_ub(1, i32::from(italic).into())?;
    sos.write_ub(1, i32::from(bold).into())?;
    sos.write_lang_code(&language_code)?;
    sos.write_net_string(font_name)?;
    sos.write_ui16(i32::try_from(glyphs.len()).unwrap_or(i32::MAX))?;
    let entry_size: i64 = if wide_offsets { 4 } else { 2 };
    let count = i64::try_from(glyphs.len()).unwrap_or(0);
    let write_offset = |sos: &mut SwfOutputStream, value: i64| -> SwfOutputResult<()> {
        if wide_offsets {
            sos.write_ui32(value)
        } else {
            sos.write_ui16(i32::try_from(value).unwrap_or(i32::MAX))
        }
    };
    if stripped {
        if !glyphs.is_empty() {
            write_offset(sos, 0)?;
        }
        if !glyphs.is_empty() || has_layout {
            write_offset(sos, entry_size * 2)?;
        }
    } else {
        for offset in &offsets {
            write_offset(sos, (count + 1) * entry_size + *offset)?;
        }
        if !glyphs.is_empty() || has_layout {
            write_offset(
                sos,
                (count + 1) * entry_size + i64::try_from(glyph_data.len()).unwrap_or(0),
            )?;
        }
        if !glyphs.is_empty() {
            sos.write_bytes(&glyph_data);
        }
    }
    for code in codes {
        if wide_codes {
            sos.write_ui16(*code)?;
        } else {
            sos.write_ui8(*code)?;
        }
    }
    if has_layout {
        sos.write_ui16(ascent)?;
        sos.write_ui16(descent)?;
        sos.write_si16(leading)?;
        for advance in advances {
            sos.write_ui16(*advance)?;
        }
        for bounds in bounds_table {
            sos.write_rect(bounds)?;
        }
        sos.write_ui16(i32::try_from(kerning.len()).unwrap_or(i32::MAX))?;
        for record in kerning {
            sos.write_kerning_record(record, wide_codes)?;
        }
    }
    Ok(())
}

/// DefineFont2Tag.getData (:281).
pub fn write_define_font2(tag: &DefineFont2Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_font23_record(
        tag.font_leading,
        &tag.font_advance_table,
        &tag.font_bounds_table,
        &tag.font_kerning_table,
        &WriteFont23BodyInputs {
            font_id: tag.font_id,
            flags: Font23Flags::bit(tag.font_flags_has_layout, Font23Flags::HAS_LAYOUT)
                | Font23Flags::bit(tag.font_flags_shift_jis, Font23Flags::SHIFT_JIS)
                | Font23Flags::bit(tag.font_flags_small_text, Font23Flags::SMALL_TEXT)
                | Font23Flags::bit(tag.font_flags_ansi, Font23Flags::ANSI)
                | Font23Flags::bit(tag.font_flags_wide_offsets, Font23Flags::WIDE_OFFSETS)
                | Font23Flags::bit(tag.font_flags_wide_codes, Font23Flags::WIDE_CODES)
                | Font23Flags::bit(tag.font_flags_italic, Font23Flags::ITALIC)
                | Font23Flags::bit(tag.font_flags_bold, Font23Flags::BOLD)
                | Font23Flags::bit(tag.stripped_shapes, Font23Flags::STRIPPED),
            language_code: tag.language_code,
            font_name: &tag.font_name,
            glyphs: &tag.glyph_shape_table,
            codes: &tag.code_table,
            ascent: tag.font_ascent,
            descent: tag.font_descent,
        },
        &mut WriteFont23BodyOutputs { sos },
    )
}

/// DefineFont3Tag.getData (:270).
pub fn write_define_font3(tag: &DefineFont3Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_font23_record(
        tag.font_leading,
        &tag.font_advance_table,
        &tag.font_bounds_table,
        &tag.font_kerning_table,
        &WriteFont23BodyInputs {
            font_id: tag.font_id,
            flags: Font23Flags::bit(tag.font_flags_has_layout, Font23Flags::HAS_LAYOUT)
                | Font23Flags::bit(tag.font_flags_shift_jis, Font23Flags::SHIFT_JIS)
                | Font23Flags::bit(tag.font_flags_small_text, Font23Flags::SMALL_TEXT)
                | Font23Flags::bit(tag.font_flags_ansi, Font23Flags::ANSI)
                | Font23Flags::bit(tag.font_flags_wide_offsets, Font23Flags::WIDE_OFFSETS)
                | Font23Flags::bit(tag.font_flags_wide_codes, Font23Flags::WIDE_CODES)
                | Font23Flags::bit(tag.font_flags_italic, Font23Flags::ITALIC)
                | Font23Flags::bit(tag.font_flags_bold, Font23Flags::BOLD)
                | Font23Flags::bit(tag.stripped_shapes, Font23Flags::STRIPPED),
            language_code: tag.language_code,
            font_name: &tag.font_name,
            glyphs: &tag.glyph_shape_table,
            codes: &tag.code_table,
            ascent: tag.font_ascent,
            descent: tag.font_descent,
        },
        &mut WriteFont23BodyOutputs { sos },
    )
}

/// DefineFont4Tag.getData (:94).
pub fn write_define_font4(tag: &DefineFont4Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_ub(5, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.font_flags_has_font_data).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_italic).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_bold).into())?;
    sos.write_string(&tag.font_name)?;
    sos.write_range(&tag.font_data);
    Ok(())
}
