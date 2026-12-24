// SPDX-License-Identifier: LGPL-3.0-or-later
//! Font info and text-record layout metrics
//! (Java `TextTag` layout accessors subset,
//! `tags/base/TextTag.java:413-570`).

use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::text_record::TextRecord;

use super::context::Converter;
use super::shape::UNIT_DIVISOR;
use ffdec_swf::numconv::round_to_i32;
use ffdec_swf::types::kerning_record::KerningRecord;

/// Default font name fallback (Java
/// `FontTag.getDefaultFontName` first
/// preference, `FontTag.java:630`).
pub const DEFAULT_FONT_NAME: &str = "Times New Roman";

/// Font style flag bits (bold/italic/small/has-layout).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FontStyleFlags(u8);

impl FontStyleFlags {
    pub const BOLD: Self = Self(1 << 0);
    pub const ITALIC: Self = Self(1 << 1);
    pub const SMALL: Self = Self(1 << 2);
    pub const HAS_LAYOUT: Self = Self(1 << 3);

    const fn bit(on: bool, flag: Self) -> Self {
        if on { flag } else { Self(0) }
    }

    fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for FontStyleFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitAnd for FontStyleFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl std::ops::Not for FontStyleFlags {
    type Output = Self;

    fn not(self) -> Self {
        Self(!self.0)
    }
}

/// Font info resolved from a font character.
#[derive(Debug, Clone, Default)]
pub struct FontInfo {
    /// Font name (DefineFontName/intag/default chain).
    pub name: String,
    /// Style flag bits (bold/italic/small/has-layout).
    pub style_flags: FontStyleFlags,
    /// Ascent (layout units).
    pub ascent: i32,
    /// Descent (layout units).
    pub descent: i32,
    /// Leading (layout units).
    pub leading: i32,
    /// Glyph advance table (layout fonts).
    pub advances: Vec<i32>,
    /// Kerning pairs (code1, code2, adjustment).
    pub kerning: Vec<(i32, i32, i32)>,
    /// Code table (glyph index -> code point).
    pub codes: Vec<i32>,
    /// Layout-unit divider (Java `FontTag.getDivider`:
    /// DefineFont3 twips = 20, others 1).
    pub divider: f64,
}

impl FontInfo {
    #[must_use]
    pub fn bold(&self) -> bool {
        self.style_flags.contains(FontStyleFlags::BOLD)
    }

    #[must_use]
    pub fn italic(&self) -> bool {
        self.style_flags.contains(FontStyleFlags::ITALIC)
    }

    #[must_use]
    pub fn small(&self) -> bool {
        self.style_flags.contains(FontStyleFlags::SMALL)
    }

    #[must_use]
    pub fn has_layout(&self) -> bool {
        self.style_flags.contains(FontStyleFlags::HAS_LAYOUT)
    }

    pub fn set_bold(&mut self, on: bool) {
        self.style_flags = (self.style_flags & !FontStyleFlags::BOLD)
            | FontStyleFlags::bit(on, FontStyleFlags::BOLD);
    }

    pub fn set_italic(&mut self, on: bool) {
        self.style_flags = (self.style_flags & !FontStyleFlags::ITALIC)
            | FontStyleFlags::bit(on, FontStyleFlags::ITALIC);
    }

    pub fn set_small(&mut self, on: bool) {
        self.style_flags = (self.style_flags & !FontStyleFlags::SMALL)
            | FontStyleFlags::bit(on, FontStyleFlags::SMALL);
    }
}

/// Resolve font info for a font character id.
#[must_use]
pub fn font_info(converter: &Converter<'_>, font_id: i32) -> FontInfo {
    let mut info = FontInfo {
        name: DEFAULT_FONT_NAME.to_string(),
        divider: 1.0,
        ..FontInfo::default()
    };
    // DefineFontName tag wins (Java getFontNameTag).
    for tag in &converter.swf.tags {
        if let ResolvedTag::DefineFontName(dfn) = tag
            && dfn.font_id == font_id
        {
            info.name.clone_from(&dfn.font_name);
            break;
        }
    }
    let Some(tag) = converter.swf.get_character(font_id) else {
        return info;
    };
    match tag {
        ResolvedTag::DefineFont2(t) => {
            fill_layout(
                &FillLayoutInputs {
                    name: &t.font_name,
                    flags: FontStyleFlags::bit(t.font_flags_bold, FontStyleFlags::BOLD)
                        | FontStyleFlags::bit(t.font_flags_italic, FontStyleFlags::ITALIC)
                        | FontStyleFlags::bit(t.font_flags_small_text, FontStyleFlags::SMALL)
                        | FontStyleFlags::bit(t.font_flags_has_layout, FontStyleFlags::HAS_LAYOUT),
                    ascent: t.font_ascent,
                    descent: t.font_descent,
                    leading: t.font_leading,
                    advances: &t.font_advance_table,
                    kerning: &t.font_kerning_table,
                    codes: &t.code_table,
                },
                &mut FillLayoutOutputs { info: &mut info },
            );
        }
        ResolvedTag::DefineFont3(t) => {
            fill_layout(
                &FillLayoutInputs {
                    name: &t.font_name,
                    flags: FontStyleFlags::bit(t.font_flags_bold, FontStyleFlags::BOLD)
                        | FontStyleFlags::bit(t.font_flags_italic, FontStyleFlags::ITALIC)
                        | FontStyleFlags::bit(t.font_flags_small_text, FontStyleFlags::SMALL)
                        | FontStyleFlags::bit(t.font_flags_has_layout, FontStyleFlags::HAS_LAYOUT),
                    ascent: t.font_ascent,
                    descent: t.font_descent,
                    leading: t.font_leading,
                    advances: &t.font_advance_table,
                    kerning: &t.font_kerning_table,
                    codes: &t.code_table,
                },
                &mut FillLayoutOutputs { info: &mut info },
            );
            info.divider = 20.0;
        }
        ResolvedTag::DefineFont4(t) => {
            // DefineFont4 carries external font data
            // (no glyph/code/layout tables in-tag).
            if info.name == DEFAULT_FONT_NAME && !t.font_name.is_empty() {
                info.name.clone_from(&t.font_name);
            }
            info.set_bold(t.font_flags_bold);
            info.set_italic(t.font_flags_italic);
        }
        ResolvedTag::DefineFont(_) => {
            info.codes = converter
                .swf
                .tags
                .iter()
                .find_map(|tag| match tag {
                    ResolvedTag::DefineFontInfo(fi) if fi.font_id == font_id => {
                        info.set_small(fi.font_flags_small_text);
                        Some(fi.code_table.clone())
                    }
                    _ => None,
                })
                .unwrap_or_default();
            if info.name == DEFAULT_FONT_NAME
                && let Some(fi) = converter.swf.tags.iter().find_map(|tag| match tag {
                    ResolvedTag::DefineFontInfo(fi) if fi.font_id == font_id => Some(fi),
                    _ => None,
                })
                && !fi.font_name.is_empty()
            {
                info.name.clone_from(&fi.font_name);
            }
        }
        _ => {}
    }
    info
}

/// Read-only inputs of [`fill_layout`].
struct FillLayoutInputs<'a> {
    pub name: &'a str,
    pub flags: FontStyleFlags,
    pub ascent: i32,
    pub descent: i32,
    pub leading: i32,
    pub advances: &'a [i32],
    pub kerning: &'a [KerningRecord],
    pub codes: &'a [i32],
}

/// Mutable outputs of [`fill_layout`].
struct FillLayoutOutputs<'a> {
    pub info: &'a mut FontInfo,
}

fn fill_layout(inputs: &FillLayoutInputs<'_>, outputs: &mut FillLayoutOutputs<'_>) {
    let name = inputs.name;
    let flags = inputs.flags;
    let ascent = inputs.ascent;
    let descent = inputs.descent;
    let leading = inputs.leading;
    let advances = inputs.advances;
    let kerning = inputs.kerning;
    let codes = inputs.codes;
    let info = &mut *outputs.info;
    if info.name == DEFAULT_FONT_NAME && !name.is_empty() {
        info.name.clear();
        info.name.push_str(name);
    }
    info.style_flags = flags;
    info.ascent = ascent;
    info.descent = descent;
    info.leading = leading;
    info.advances = advances.to_vec();
    info.kerning = kerning
        .iter()
        .map(|k| {
            (
                k.font_kerning_code1,
                k.font_kerning_code2,
                k.font_kerning_adjustment,
            )
        })
        .collect();
    info.codes = codes.to_vec();
}

/// Glyph index -> character (Java
/// `glyphToChar`; charset conversion skipped,
/// deviation documented at module level).
#[must_use]
pub fn glyph_to_char(info: &FontInfo, glyph_index: i32) -> char {
    let idx = usize::try_from(glyph_index).unwrap_or(usize::MAX);
    info.codes
        .get(idx)
        .and_then(|code| u32::try_from(*code).ok())
        .and_then(char::from_u32)
        .unwrap_or('?')
}

/// Record text (Java `TEXTRECORD.getText`).
#[must_use]
pub fn record_text(info: &FontInfo, record: &TextRecord) -> String {
    record
        .glyph_entries
        .iter()
        .map(|entry| glyph_to_char(info, entry.glyph_index))
        .collect()
}

fn kerning_adjustment(info: &FontInfo, g1: i32, g2: i32) -> i32 {
    let c1 = info
        .codes
        .get(usize::try_from(g1).unwrap_or(usize::MAX))
        .copied();
    let c2 = info
        .codes
        .get(usize::try_from(g2).unwrap_or(usize::MAX))
        .copied();
    if let (Some(c1), Some(c2)) = (c1, c2) {
        for (k1, k2, adj) in &info.kerning {
            if *k1 == c1 && *k2 == c2 {
                return *adj;
            }
        }
    }
    0
}

/// Per-record layout attributes (Java
/// `getTextRecordsAttributes` subset):
/// (leftMargins, letterSpacings, lineSpacing)
/// in twips.
#[must_use]
pub fn records_attributes(
    converter: &Converter<'_>,
    records: &[TextRecord],
) -> (Vec<i32>, Vec<i32>, i32) {
    let mut left_margins = Vec::with_capacity(records.len());
    let mut letter_spacings = Vec::with_capacity(records.len());
    let mut top = 0.0_f64;
    let mut ascent = 0.0_f64;
    let mut descent = 0.0_f64;
    let mut line_spacing = 0_i32;
    let mut first_line = true;
    let mut info = FontInfo::default();
    let mut text_height = 0;
    for record in records {
        if record.style_flags_has_font {
            info = font_info(converter, record.font_id);
            text_height = record.text_height;
            if info.has_layout() {
                let divider = info.divider;
                ascent = f64::from(info.ascent) * f64::from(text_height)
                    / 1024.0
                    / divider
                    / UNIT_DIVISOR;
                descent = f64::from(info.descent) * f64::from(text_height)
                    / 1024.0
                    / divider
                    / UNIT_DIVISOR;
                let _leading = f64::from(info.leading) * f64::from(text_height)
                    / 1024.0
                    / divider
                    / UNIT_DIVISOR;
            }
        }
        let mut current_left_margin = 0;
        if record.style_flags_has_x_offset {
            current_left_margin = record.x_offset;
        }
        if record.style_flags_has_y_offset {
            if first_line {
                top = ascent;
            } else {
                top += ascent + descent;
                let topint = round_to_i32(top * UNIT_DIVISOR);
                line_spacing = record.y_offset - topint;
                top += f64::from(line_spacing) / UNIT_DIVISOR;
            }
        }
        first_line = false;
        left_margins.push(current_left_margin);
        let mut letter_spacing = i32::MAX;
        if info.has_layout() {
            for (e, entry) in record.glyph_entries.iter().enumerate() {
                let kerning = if e + 1 < record.glyph_entries.len() {
                    kerning_adjustment(
                        &info,
                        entry.glyph_index,
                        record.glyph_entries[e + 1].glyph_index,
                    )
                } else {
                    0
                };
                let advance = info
                    .advances
                    .get(usize::try_from(entry.glyph_index).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0);
                let default_advance = round_to_i32(
                    f64::from(text_height) * f64::from(advance + kerning) / (1024.0 * info.divider),
                );
                let new_spacing = entry.glyph_advance - default_advance;
                if record.glyph_entries.len() == 1 {
                    letter_spacing = 0;
                } else if e + 1 != record.glyph_entries.len() && new_spacing < letter_spacing {
                    letter_spacing = new_spacing;
                }
            }
        } else {
            // Non-layout device fonts: upstream
            // uses AWT advances (or 0 without
            // mapped layout); port uses 0.
            letter_spacing = 0;
        }
        letter_spacings.push(letter_spacing);
    }
    (left_margins, letter_spacings, line_spacing)
}
