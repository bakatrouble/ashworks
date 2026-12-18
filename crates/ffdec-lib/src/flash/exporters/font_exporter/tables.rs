// SPDX-License-Identifier: LGPL-3.0-or-later
//! `name`/`OS/2` table builders for the font
//! exporter (split of `super` for the layout
//! gate).

use font_types::{NameId, Tag};
use read_fonts::tables::os2::SelectionFlags;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::Os2;

use super::FontTagRef;
use super::outlines::clamp_u16;
use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::swf::Swf;

/// Windows name records (family/subfamily/full/
/// version/PostScript), sorted by name id.
pub(super) fn name_table(tag: &FontTagRef<'_>, swf: &Swf) -> Name {
    let intag = tag.font_name_intag(swf);
    let family = if intag.is_empty() {
        "noname".to_string()
    } else {
        make_file_name(&intag)
    };
    let bold = tag.is_bold(swf);
    let italic = tag.is_italic(swf);
    let subfamily = match (bold, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    };
    let full = if subfamily == "Regular" {
        family.clone()
    } else {
        format!("{family} {subfamily}")
    };
    let ps_name: String = full
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let ps_name = if ps_name.is_empty() {
        "Font".to_string()
    } else {
        ps_name
    };
    let mut records: Vec<NameRecord> = Vec::new();
    for (name_id, value) in [
        (1u16, &family),
        (2u16, &subfamily.to_string()),
        (4u16, &full),
        (5u16, &"Version 1.0".to_string()),
        (6u16, &ps_name),
    ] {
        records.push(NameRecord {
            platform_id: 3,
            encoding_id: 1,
            language_id: 0x0409,
            name_id: NameId::new(name_id),
            string: value.clone().into(),
        });
    }
    Name {
        name_record: records,
        lang_tag_record: None,
    }
}

/// Minimal OS/2 (v0 layout by default flags).
pub(super) fn os2_table(
    tag: &FontTagRef<'_>,
    swf: &Swf,
    ascender: i16,
    descender: i16,
    codes: &[u32],
) -> Os2 {
    let bold = tag.is_bold(swf);
    let italic = tag.is_italic(swf);
    let mut selection = SelectionFlags::empty();
    if bold {
        selection |= SelectionFlags::BOLD;
    }
    if italic {
        selection |= SelectionFlags::ITALIC;
    }
    let first = codes.iter().min().copied().unwrap_or(0);
    let last = codes.iter().max().copied().unwrap_or(0);
    Os2 {
        x_avg_char_width: 0,
        us_weight_class: if bold { 700 } else { 400 },
        us_width_class: 5,
        fs_type: 0,
        y_subscript_x_size: 650,
        y_subscript_y_size: 600,
        y_subscript_x_offset: 0,
        y_subscript_y_offset: 75,
        y_superscript_x_size: 650,
        y_superscript_y_size: 600,
        y_superscript_x_offset: 0,
        y_superscript_y_offset: 350,
        y_strikeout_size: 50,
        y_strikeout_position: 300,
        s_family_class: 0,
        panose_10: [0; 10],
        ul_unicode_range_1: 0,
        ul_unicode_range_2: 0,
        ul_unicode_range_3: 0,
        ul_unicode_range_4: 0,
        ach_vend_id: Tag::new(b"FFDC"),
        fs_selection: selection,
        us_first_char_index: clamp_u16(f64::from(first)),
        us_last_char_index: clamp_u16(f64::from(last)),
        s_typo_ascender: ascender,
        s_typo_descender: descender,
        s_typo_line_gap: 0,
        us_win_ascent: u16::try_from(ascender).unwrap_or(0),
        us_win_descent: descender.unsigned_abs(),
        ul_code_page_range_1: None,
        ul_code_page_range_2: None,
        sx_height: None,
        s_cap_height: None,
        us_default_char: None,
        us_break_char: None,
        us_max_context: None,
        us_lower_optical_point_size: None,
        us_upper_optical_point_size: None,
    }
}
