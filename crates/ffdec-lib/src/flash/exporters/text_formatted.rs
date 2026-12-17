// SPDX-License-Identifier: LGPL-3.0-or-later
//! FORMATTED text mode (Java `StaticTextTag.getFormattedText`,
//! StaticTextTag.java:275-465 + helpers :917-991): highlighted
//! spans port as plain text (dropped port-wide, text-equal).
//! Deviations: non-layout fonts report advance 0 (Java uses
//! AWT system metrics); `Helper.newLine` ports as `\n`.

use std::collections::HashSet;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::types::text_record::TextRecord;

use super::text_exporter::StaticText;

/// Font surface for formatted rendering (Java
/// `FontTag` subset: code table, advances,
/// kerning pairs, layout flag, divider).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedFont {
    /// Glyph index to code point table.
    pub code_table: Vec<i32>,
    /// Per-glyph advances (layout fonts).
    pub advances: Vec<i32>,
    /// Kerning pairs `(code1, code2, adjustment)`.
    pub kerning: Vec<(i32, i32, i32)>,
    /// Has layout flag (Java `hasLayout`).
    pub has_layout: bool,
    /// Font divider (Java `getDivider`).
    pub divider: i32,
}

impl FormattedFont {
    /// Glyph to char (Java `glyphToChar`; OOB yields U+FFFD).
    #[must_use]
    pub fn glyph_to_char(&self, glyph_index: i32) -> char {
        match usize::try_from(glyph_index)
            .ok()
            .and_then(|i| self.code_table.get(i))
        {
            Some(&cp) => char::from_u32(u32::try_from(cp).unwrap_or(0)).unwrap_or('\u{FFFD}'),
            None => '\u{FFFD}',
        }
    }

    /// Glyph advance (Java `getGlyphAdvance`).
    #[must_use]
    pub fn get_glyph_advance(&self, glyph_index: i32) -> i32 {
        usize::try_from(glyph_index)
            .ok()
            .and_then(|i| self.advances.get(i))
            .copied()
            .unwrap_or(0)
    }

    /// Kerning adjustment (Java `getCharKerningAdjustment`).
    #[must_use]
    pub fn get_char_kerning_adjustment(&self, c: char, next: char) -> i32 {
        let (c_code, next_code) = (c as i32, next as i32);
        self.kerning
            .iter()
            .find(|entry| entry.0 == c_code && entry.1 == next_code)
            .map_or(0, |entry| entry.2)
    }
}

/// Advance at a font size (Java `getAdvance` :917-935).
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int) Math.round cast truncates like upstream"
)]
pub fn get_advance(
    font: &FormattedFont,
    glyph_index: i32,
    text_height: i32,
    c: char,
    next_char: Option<char>,
) -> i32 {
    if font.has_layout {
        let kerning = next_char.map_or(0, |next| font.get_char_kerning_adjustment(c, next));
        let advance = f64::from(text_height)
            * f64::from(font.get_glyph_advance(glyph_index) + kerning)
            / (f64::from(font.divider) * 1024.0);
        advance.round() as i32
    } else {
        0
    }
}

/// Letter-spacing detection (Java `detectLetterSpacing` :941-991).
#[must_use]
pub fn detect_letter_spacing(record: &TextRecord, font: &FormattedFont, text_height: i32) -> i32 {
    let glyph_entries = &record.glyph_entries;
    if glyph_entries.len() < 2 {
        return 0;
    }
    let mut min_letter_spacing = i32::MAX;
    let mut num_negatives = 0;
    let mut num_min = 0;
    for i in 0..glyph_entries.len() - 1 {
        let glyph = &glyph_entries[i];
        let next_glyph = &glyph_entries[i + 1];
        let c = font.glyph_to_char(glyph.glyph_index);
        let next_char = font.glyph_to_char(next_glyph.glyph_index);
        let advance = get_advance(font, glyph.glyph_index, text_height, c, Some(next_char));
        let letter_spacing = glyph.glyph_advance - advance;
        if letter_spacing < 0 {
            num_negatives += 1;
        }
        if letter_spacing == min_letter_spacing {
            num_min += 1;
        }
        if letter_spacing < min_letter_spacing {
            min_letter_spacing = letter_spacing;
            num_min = 1;
        }
    }
    if min_letter_spacing < 0 && num_negatives < glyph_entries.len() / 2 {
        min_letter_spacing = 0;
    }
    if num_min == 1 { 0 } else { min_letter_spacing }
}

/// Formatted text for one tag (Java `getFormattedText` :275-465).
#[must_use]
#[allow(
    clippy::format_push_string,
    reason = "Java StringBuilder append chains ported statement-for-statement"
)]
pub fn get_formatted_text(
    tag: StaticText<'_>,
    ignore_letter_spacing: bool,
    mut resolve_font: impl FnMut(i32) -> Option<FormattedFont>,
) -> String {
    let mut out = String::new();
    out.push_str("[\n");
    let bounds = tag.text_bounds();
    let matrix = tag.text_matrix();
    out.push_str(&format!("xmin {}\n", bounds.x_min));
    out.push_str(&format!("ymin {}\n", bounds.y_min));
    out.push_str(&format!("xmax {}\n", bounds.x_max));
    out.push_str(&format!("ymax {}\n", bounds.y_max));
    if matrix.translate_x != 0 {
        out.push_str(&format!("translatex {}\n", matrix.translate_x));
    }
    if matrix.translate_y != 0 {
        out.push_str(&format!("translatey {}\n", matrix.translate_y));
    }
    if matrix.has_scale {
        out.push_str(&format!(
            "scalexf {}\n",
            crate::flash::types::matrix::java_float_to_string(matrix.scale_x)
        ));
        out.push_str(&format!(
            "scaleyf {}\n",
            crate::flash::types::matrix::java_float_to_string(matrix.scale_y)
        ));
    }
    if matrix.has_rotate {
        out.push_str(&format!(
            "rotateskew0f {}\n",
            crate::flash::types::matrix::java_float_to_string(matrix.rotate_skew0)
        ));
        out.push_str(&format!(
            "rotateskew1f {}\n",
            crate::flash::types::matrix::java_float_to_string(matrix.rotate_skew1)
        ));
    }
    out.push(']');

    let text_num = tag.text_num();
    let mut current_font: Option<FormattedFont> = None;
    let mut text_height = 12;
    let mut prev_letter_spacing = 0;
    for record in tag.text_records() {
        out.push_str(&render_record(
            record,
            text_num,
            ignore_letter_spacing,
            &mut current_font,
            &mut text_height,
            &mut prev_letter_spacing,
            &mut resolve_font,
        ));
    }
    out
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::format_push_string,
    reason = "faithful port of the Java per-record rendering loop (StaticTextTag.java:298-465)"
)]
fn render_record(
    record: &TextRecord,
    text_num: i32,
    ignore_letter_spacing: bool,
    current_font: &mut Option<FormattedFont>,
    text_height: &mut i32,
    prev_letter_spacing: &mut i32,
    resolve_font: &mut impl FnMut(i32) -> Option<FormattedFont>,
) -> String {
    let mut out = String::new();
    let any_style = record.style_flags_has_font
        || record.style_flags_has_color
        || record.style_flags_has_x_offset
        || record.style_flags_has_y_offset;
    let mut letter_spacing = 0;
    if any_style {
        out.push_str("[\n");
        if record.style_flags_has_font {
            if let Some(resolved) = resolve_font(record.font_id) {
                *current_font = Some(resolved);
            }
            out.push_str(&format!("font {}\n", record.font_id));
            out.push_str(&format!("height {}\n", record.text_height));
            *text_height = record.text_height;
        }
        if !ignore_letter_spacing && let Some(fnt) = current_font.as_ref() {
            letter_spacing = detect_letter_spacing(record, fnt, *text_height);
            if letter_spacing != *prev_letter_spacing {
                out.push_str(&format!("letterspacing {letter_spacing}\n"));
            }
            *prev_letter_spacing = letter_spacing;
        }
        if record.style_flags_has_color {
            if text_num == 1 {
                if let Some(color) = &record.text_color {
                    out.push_str(&format!("color {}\n", color.to_hex_rgb()));
                }
            } else if let Some(color) = &record.text_color_a {
                out.push_str(&format!("color {}\n", color.to_hex_argb()));
            }
        }
        if record.style_flags_has_x_offset {
            out.push_str(&format!("x {}\n", record.x_offset));
        }
        if record.style_flags_has_y_offset {
            out.push_str(&format!("y {}\n", record.y_offset));
        }
    }

    let Some(fnt) = current_font.clone() else {
        out.push_str(&format!("Font with id={} was not found.", record.font_id));
        return out;
    };
    let (simple_spacing, spacing) = compute_spacings(
        record,
        &fnt,
        *text_height,
        letter_spacing,
        ignore_letter_spacing,
    );
    if !any_style && (!simple_spacing.is_empty() || !spacing.is_empty()) {
        out.push_str("[\nresetspacing\n");
    }
    for (c, value) in &simple_spacing {
        out.push_str(&format!(
            "spacing \"{}\" {value}\n",
            escape_action_script_string(&c.to_string())
        ));
    }
    for (key, value) in &spacing {
        let mut chars = key.chars();
        let first = chars.next().unwrap_or_default();
        let second = chars.next();
        out.push_str(&format!(
            "spacingpair \"{}\" ",
            escape_action_script_string(&first.to_string())
        ));
        match second {
            Some(second) => out.push_str(&format!(
                "\"{}\" ",
                escape_action_script_string(&second.to_string())
            )),
            None => out.push_str("\"\" "),
        }
        out.push_str(&format!("{value}\n"));
    }
    if any_style || !simple_spacing.is_empty() || !spacing.is_empty() {
        out.push(']');
    }
    for (i, glyph_entry) in record.glyph_entries.iter().enumerate() {
        let c = fnt.glyph_to_char(glyph_entry.glyph_index);
        out.push_str(&c.to_string().replace('[', "\\[").replace(']', "\\]"));
        if !ignore_letter_spacing {
            let next_char = record
                .glyph_entries
                .get(i + 1)
                .map(|next| fnt.glyph_to_char(next.glyph_index));
            let mut key: String = c.to_string();
            if let Some(next) = next_char {
                key.push(next);
            }
            let in_pairs = spacing.iter().any(|entry| entry.0 == key);
            let in_simple = simple_spacing.iter().any(|entry| entry.0 == c);
            if !in_pairs && !in_simple {
                let advance =
                    get_advance(&fnt, glyph_entry.glyph_index, *text_height, c, next_char);
                let delta = glyph_entry.glyph_advance - advance;
                if delta != letter_spacing {
                    out.push_str(&format!("[space {}]", delta - letter_spacing));
                }
            }
        }
    }
    out
}

/// Per-record spacing tables (Java :346-420).
#[allow(
    clippy::type_complexity,
    clippy::cognitive_complexity,
    reason = "Java spacing tables (simple + pair maps) returned together"
)]
fn compute_spacings(
    record: &TextRecord,
    fnt: &FormattedFont,
    text_height: i32,
    letter_spacing: i32,
    ignore_letter_spacing: bool,
) -> (Vec<(char, i32)>, Vec<(String, i32)>) {
    let mut spacing: Vec<(String, i32)> = Vec::new();
    let mut ignored: HashSet<String> = HashSet::new();
    let mut char_to_spacing: Vec<(char, Vec<i32>)> = Vec::new();
    let mut char_count: Vec<(char, i32)> = Vec::new();
    if record.glyph_entries.len() > 1 {
        for (i, glyph_entry) in record.glyph_entries.iter().enumerate() {
            let c = fnt.glyph_to_char(glyph_entry.glyph_index);
            let next_char = record
                .glyph_entries
                .get(i + 1)
                .map(|next| fnt.glyph_to_char(next.glyph_index));
            let advance = get_advance(fnt, glyph_entry.glyph_index, text_height, c, next_char);
            let delta = glyph_entry.glyph_advance - advance;
            let mut key: String = c.to_string();
            if let Some(next) = next_char {
                key.push(next);
            }
            let spacing_val = delta - letter_spacing;
            match char_to_spacing.iter_mut().find(|entry| entry.0 == c) {
                Some(entry) => {
                    if !entry.1.contains(&spacing_val) {
                        entry.1.push(spacing_val);
                    }
                }
                None => char_to_spacing.push((c, vec![spacing_val])),
            }
            match char_count.iter_mut().find(|entry| entry.0 == c) {
                Some(count) => count.1 += 1,
                None => char_count.push((c, 1)),
            }
            if delta != letter_spacing && !ignore_letter_spacing {
                if ignored.contains(&key) {
                    continue;
                }
                if let Some(existing) = spacing.iter().find(|entry| entry.0 == key) {
                    if existing.1 != spacing_val {
                        spacing.retain(|entry| entry.0 != key);
                        ignored.insert(key);
                    }
                } else {
                    spacing.push((key, spacing_val));
                }
            }
        }
    }
    let mut simple: Vec<(char, i32)> = Vec::new();
    let keys: Vec<String> = spacing.iter().map(|entry| entry.0.clone()).collect();
    for key in keys {
        let Some(c) = key.chars().next() else {
            continue;
        };
        let distinct = char_to_spacing
            .iter()
            .find(|entry| entry.0 == c)
            .map_or(0, |entry| entry.1.len());
        let count = char_count
            .iter()
            .find(|entry| entry.0 == c)
            .map_or(0, |entry| entry.1);
        if distinct == 1 && count > 1 {
            spacing.retain(|entry| entry.0 != key);
            if let Some(values) = char_to_spacing
                .iter()
                .find(|entry| entry.0 == c)
                .map(|entry| entry.1.clone())
                && let Some(value) = values.first()
            {
                match simple.iter_mut().find(|entry| entry.0 == c) {
                    Some(existing) => existing.1 = *value,
                    None => simple.push((c, *value)),
                }
            }
        }
    }
    (simple, spacing)
}
