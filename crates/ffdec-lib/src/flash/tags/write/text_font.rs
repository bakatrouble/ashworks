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
use crate::flash::tags::define_text_format_tag::DefineTextFormatTag;
use crate::flash::tags::define_text_tag::DefineTextTag;
use crate::flash::tags::define_text2_tag::DefineText2Tag;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;
use crate::flash::types::text_record::TextRecord;

fn write_static_text(
    character_id: i32,
    text_bounds: &Rect,
    text_matrix: &Matrix,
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
