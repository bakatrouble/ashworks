// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: text/font family (Java
//! per-tag writers; citations inline).
//! DefineFont2/3 `checkWideParameters`
//! (DefineFont2Tag.java:232) is applied to
//! effective local flags instead of mutating
//! the tag (see `effective_wide_flags`).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_edit_text_tag::DefineEditTextTag;
use crate::flash::tags::define_font_align_zones_tag::DefineFontAlignZonesTag;
use crate::flash::tags::define_font_info_tag::DefineFontInfoTag;
use crate::flash::tags::define_font_info2_tag::DefineFontInfo2Tag;
use crate::flash::tags::define_font_name_tag::DefineFontNameTag;
use crate::flash::tags::define_font_tag::DefineFontTag;
use crate::flash::tags::define_font2_tag::DefineFont2Tag;
use crate::flash::tags::define_font3_tag::DefineFont3Tag;
use crate::flash::tags::define_font4_tag::DefineFont4Tag;
use crate::flash::tags::define_text_format_tag::DefineTextFormatTag;
use crate::flash::tags::define_text_tag::DefineTextTag;
use crate::flash::tags::define_text2_tag::DefineText2Tag;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape::Shape;
use crate::flash::types::text_record::TextRecord;

fn write_static_text(
    character_id: i32,
    text_bounds: &Rect,
    text_matrix: &crate::flash::types::matrix::Matrix,
    text_records: &[TextRecord],
    text_num: i32,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    // StaticTextTag.getData (StaticTextTag.java:145);
    // glyph/advance bits recomputed like upstream
    // (the _debugCopy maxima are omitted).
    sos.write_ui16(character_id)?;
    sos.write_rect(text_bounds)?;
    sos.write_matrix(text_matrix)?;
    let mut glyph_bits = 0;
    let mut advance_bits = 0;
    for record in text_records {
        for entry in &record.glyph_entries {
            glyph_bits = SwfOutputStream::enlarge_bit_count_u(glyph_bits, entry.glyph_index);
            advance_bits = SwfOutputStream::enlarge_bit_count_s(advance_bits, entry.glyph_advance);
        }
    }
    sos.write_ui8(glyph_bits)?;
    sos.write_ui8(advance_bits)?;
    for record in text_records {
        sos.write_text_record(record, text_num, glyph_bits, advance_bits)?;
    }
    sos.write_ui8(0)
}

/// DefineTextTag.getData (via StaticTextTag:145,
/// textNum 1).
pub fn write_define_text(tag: &DefineTextTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_static_text(
        tag.character_id,
        &tag.text_bounds,
        &tag.text_matrix,
        &tag.text_records,
        1,
        sos,
    )
}

/// DefineText2Tag.getData (via StaticTextTag:145,
/// textNum 2).
pub fn write_define_text2(tag: &DefineText2Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_static_text(
        tag.character_id,
        &tag.text_bounds,
        &tag.text_matrix,
        &tag.text_records,
        2,
        sos,
    )
}

/// DefineEditTextTag.getData (:424).
pub fn write_define_edit_text(
    tag: &DefineEditTextTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_rect(&tag.bounds)?;
    sos.write_ub(1, i32::from(tag.has_text).into())?;
    sos.write_ub(1, i32::from(tag.word_wrap).into())?;
    sos.write_ub(1, i32::from(tag.multiline).into())?;
    sos.write_ub(1, i32::from(tag.password).into())?;
    sos.write_ub(1, i32::from(tag.read_only).into())?;
    sos.write_ub(1, i32::from(tag.has_text_color).into())?;
    sos.write_ub(1, i32::from(tag.has_max_length).into())?;
    sos.write_ub(1, i32::from(tag.has_font).into())?;
    sos.write_ub(1, i32::from(tag.has_font_class).into())?;
    sos.write_ub(1, i32::from(tag.auto_size).into())?;
    sos.write_ub(1, i32::from(tag.has_layout).into())?;
    sos.write_ub(1, i32::from(tag.no_select).into())?;
    sos.write_ub(1, i32::from(tag.border).into())?;
    sos.write_ub(1, i32::from(tag.was_static).into())?;
    sos.write_ub(1, i32::from(tag.html).into())?;
    sos.write_ub(1, i32::from(tag.use_outlines).into())?;
    if tag.has_font {
        sos.write_ui16(tag.font_id)?;
    }
    if tag.has_font_class {
        let class = tag.font_class.clone().unwrap_or_default();
        sos.write_string(&class)?;
    }
    if tag.has_font || tag.has_font_class {
        sos.write_ui16(tag.font_height)?;
    }
    if tag.has_text_color {
        let color = tag.text_color.unwrap_or_default();
        sos.write_rgba(&color)?;
    }
    if tag.has_max_length {
        sos.write_ui16(tag.max_length)?;
    }
    if tag.has_layout {
        sos.write_ui8(tag.align)?;
        sos.write_ui16(tag.left_margin)?;
        sos.write_ui16(tag.right_margin)?;
        sos.write_ui16(tag.indent)?;
        sos.write_si16(tag.leading)?;
    }
    sos.write_string(&tag.variable_name)?;
    if tag.has_text {
        let text = tag.initial_text.clone().unwrap_or_default();
        sos.write_string(&text)?;
    }
    Ok(())
}

/// DefineTextFormatTag.getData (:81).
pub fn write_define_text_format(
    tag: &DefineTextFormatTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.text_id)?;
    sos.write_rect(&tag.bounds)?;
    sos.write_text_format_records(&tag.records)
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

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::fn_params_excessive_bools,
    reason = "Font2/3 shared body mirrors the Java getData field list"
)]
fn write_font23_body(
    font_id: i32,
    has_layout: bool,
    shift_jis: bool,
    small_text: bool,
    ansi: bool,
    wide_offsets_flag: bool,
    wide_codes_flag: bool,
    italic: bool,
    bold: bool,
    language_code: crate::flash::types::lang_code::LangCode,
    font_name: &str,
    glyphs: &[Shape],
    codes: &[i32],
    stripped: bool,
    ascent: i32,
    descent: i32,
    leading: i32,
    advances: &[i32],
    bounds_table: &[Rect],
    kerning: &[crate::flash::types::kerning_record::KerningRecord],
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    // DefineFont2Tag.getData (:281) /
    // DefineFont3Tag.getData (:270), shared body.
    let (wide_offsets, wide_codes) = effective_wide_flags(
        wide_offsets_flag,
        wide_codes_flag,
        glyphs,
        codes,
        sos.get_version(),
        sos.get_charset(),
    );
    let mut glyph_data: Vec<u8> = Vec::new();
    let mut offsets: Vec<i64> = Vec::new();
    if !stripped {
        let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
        for glyph in glyphs {
            offsets.push(scratch.get_pos());
            scratch.write_shape(glyph, 1)?;
        }
        glyph_data = scratch.finish();
    }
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
    write_font23_body(
        tag.font_id,
        tag.font_flags_has_layout,
        tag.font_flags_shift_jis,
        tag.font_flags_small_text,
        tag.font_flags_ansi,
        tag.font_flags_wide_offsets,
        tag.font_flags_wide_codes,
        tag.font_flags_italic,
        tag.font_flags_bold,
        tag.language_code,
        &tag.font_name,
        &tag.glyph_shape_table,
        &tag.code_table,
        tag.stripped_shapes,
        tag.font_ascent,
        tag.font_descent,
        tag.font_leading,
        &tag.font_advance_table,
        &tag.font_bounds_table,
        &tag.font_kerning_table,
        sos,
    )
}

/// DefineFont3Tag.getData (:270).
pub fn write_define_font3(tag: &DefineFont3Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_font23_body(
        tag.font_id,
        tag.font_flags_has_layout,
        tag.font_flags_shift_jis,
        tag.font_flags_small_text,
        tag.font_flags_ansi,
        tag.font_flags_wide_offsets,
        tag.font_flags_wide_codes,
        tag.font_flags_italic,
        tag.font_flags_bold,
        tag.language_code,
        &tag.font_name,
        &tag.glyph_shape_table,
        &tag.code_table,
        tag.stripped_shapes,
        tag.font_ascent,
        tag.font_descent,
        tag.font_leading,
        &tag.font_advance_table,
        &tag.font_bounds_table,
        &tag.font_kerning_table,
        sos,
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

/// DefineFontInfoTag.getData (:117).
pub fn write_define_font_info(
    tag: &DefineFontInfoTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_net_string(&tag.font_name)?;
    sos.write_ub(2, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.font_flags_small_text).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_shift_jis).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_ansi).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_italic).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_bold).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_wide_codes).into())?;
    for code in &tag.code_table {
        if tag.font_flags_wide_codes {
            sos.write_ui16(*code)?;
        } else {
            sos.write_ui8(*code)?;
        }
    }
    Ok(())
}

/// DefineFontInfo2Tag.getData (:119).
pub fn write_define_font_info2(
    tag: &DefineFontInfo2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_net_string(&tag.font_name)?;
    sos.write_ub(2, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.font_flags_small_text).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_shift_jis).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_ansi).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_italic).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_bold).into())?;
    sos.write_ub(1, i32::from(tag.font_flags_wide_codes).into())?;
    sos.write_lang_code(&tag.language_code)?;
    for code in &tag.code_table {
        sos.write_ui16(*code)?;
    }
    Ok(())
}

/// DefineFontNameTag.getData (:80).
pub fn write_define_font_name(
    tag: &DefineFontNameTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_string(&tag.font_name)?;
    sos.write_string(&tag.font_copyright)
}

/// DefineFontAlignZonesTag.getData (:99).
pub fn write_define_font_align_zones(
    tag: &DefineFontAlignZonesTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_ub(2, i64::from(tag.csm_table_hint))?;
    sos.write_ub(6, i64::from(tag.reserved))?;
    for zone in &tag.zone_table {
        sos.write_zone_record(zone)?;
    }
    Ok(())
}
