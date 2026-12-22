// SPDX-License-Identifier: LGPL-3.0-or-later
//! Spacing-table and glyph rendering of
//! `text_formatted` (split for the layout limit).

use std::fmt::Write as _;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::types::text_record::TextRecord;

use super::text_formatted::{FormattedFont, SpacingTables, get_advance};

/// Spacing-table rendering of
/// `text_formatted::render_record`.
pub(super) fn render_spacing_tables(
    out: &mut String,
    simple_spacing: &[(char, i32)],
    spacing: &[(String, i32)],
    any_style: bool,
) {
    if !any_style && (!simple_spacing.is_empty() || !spacing.is_empty()) {
        out.push_str("[\nresetspacing\n");
    }
    for (c, value) in simple_spacing {
        let _ = writeln!(
            out,
            "spacing \"{}\" {value}",
            escape_action_script_string(&c.to_string())
        );
    }
    for (key, value) in spacing {
        let mut chars = key.chars();
        let first = chars.next().unwrap_or_default();
        let second = chars.next();
        let _ = write!(
            out,
            "spacingpair \"{}\" ",
            escape_action_script_string(&first.to_string())
        );
        match second {
            Some(second) => {
                let _ = write!(
                    out,
                    "\"{}\" ",
                    escape_action_script_string(&second.to_string())
                );
            }
            None => out.push_str("\"\" "),
        }
        let _ = writeln!(out, "{value}");
    }
    if any_style || !simple_spacing.is_empty() || !spacing.is_empty() {
        out.push(']');
    }
}

/// Glyph rendering of `text_formatted::render_record`:
/// code points plus `[space N]` corrections.
pub(super) fn render_glyphs(
    out: &mut String,
    record: &TextRecord,
    fnt: &FormattedFont,
    text_height: i32,
    ignore_letter_spacing: bool,
    letter_spacing: i32,
    tables: &SpacingTables,
) {
    let (simple_spacing, spacing) = tables;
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
                let advance = get_advance(fnt, glyph_entry.glyph_index, text_height, c, next_char);
                let delta = glyph_entry.glyph_advance - advance;
                if delta != letter_spacing {
                    let _ = write!(out, "[space {}]", delta - letter_spacing);
                }
            }
        }
    }
}
