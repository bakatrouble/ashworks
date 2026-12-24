// SPDX-License-Identifier: LGPL-3.0-or-later
//! Font conversion (Java `convertFonts`,
//! `XFLConverter.java:3301-3410`, and
//! `CharacterRanges` embed-range tables from
//! `tags/font/character_ranges.txt`).
//!
//! Deviation: installed-font PostScript-name
//! mapping (AWT) is skipped; the raw font
//! family name is emitted.

use ash_xfl::FontItem;
use ffdec_swf::exporters::font_exporter::{FontTagRef, export_font_ttf, font_export_file_name};
use ffdec_swf::tags::resolved_tag::ResolvedTag;

use super::context::Converter;
use super::text::{DEFAULT_FONT_NAME, font_info, glyph_to_char};

/// Embedded `character_ranges.txt` (ported
/// copy with provenance header comment).
const CHARACTER_RANGES: &str = include_str!("../resources/character_ranges.txt");

fn parse_ranges(text: &str) -> Vec<Vec<i32>> {
    let mut languages = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((_, ranges)) = line.split_once(':') else {
            continue;
        };
        let mut codes = Vec::new();
        for part in ranges.split(',') {
            let part = part.trim();
            if let Some((from, to)) = part.split_once('-') {
                if let (Ok(from), Ok(to)) =
                    (i32::from_str_radix(from, 16), i32::from_str_radix(to, 16))
                {
                    codes.extend(from..=to);
                }
            } else if let Ok(code) = i32::from_str_radix(part, 16) {
                codes.push(code);
            }
        }
        languages.push(codes);
    }
    languages
}

/// Exportable font-tag reference for the classic
/// font exporter (`DefineFont4` has its own exporter).
fn font_tag_ref(tag: &ResolvedTag) -> Option<FontTagRef<'_>> {
    match tag {
        ResolvedTag::DefineFont(t) => Some(FontTagRef::DefineFont(t)),
        ResolvedTag::DefineFont2(t) => Some(FontTagRef::DefineFont2(t)),
        ResolvedTag::DefineFont3(t) => Some(FontTagRef::DefineFont3(t)),
        _ => None,
    }
}

/// Font characters string (Java
/// `FontTag.getCharacters()`): every glyph
/// mapped through `glyphToChar`.
#[must_use]
pub fn font_characters(converter: &Converter<'_>, font_id: i32) -> String {
    let info = font_info(converter, font_id);
    let count = info.codes.len();
    let mut ret = String::new();
    for index in 0..count {
        let glyph = i32::try_from(index).unwrap_or(-1);
        ret.push(glyph_to_char(&info, glyph));
    }
    ret
}

/// Convert all fonts (Java `convertFonts`).
pub fn convert_fonts(converter: &mut Converter<'_>) -> Vec<FontItem> {
    let ranges = parse_ranges(CHARACTER_RANGES);
    let mut items = Vec::new();
    let mut font_counter = 0;
    for character_id in converter.character_ids() {
        let Some(tag) = converter.swf.get_character(character_id) else {
            continue;
        };
        if !super::character::is_font(tag) {
            continue;
        }
        let info = font_info(converter, character_id);
        let font_chars = font_characters(converter, character_id);
        if font_chars.is_empty() {
            continue;
        }
        let mut embed_ranges = String::new();
        let mut embedded: Vec<char> = font_chars.chars().collect();
        let mut has_all_ranges = false;
        for (range_index, codes) in ranges.iter().enumerate() {
            let has_all = codes.iter().all(|code| {
                u32::try_from(*code)
                    .ok()
                    .and_then(char::from_u32)
                    .is_some_and(|c| font_chars.contains(c))
            });
            if has_all {
                embedded.retain(|c| {
                    !codes
                        .iter()
                        .filter_map(|code| u32::try_from(*code).ok().and_then(char::from_u32))
                        .any(|code_char| code_char == *c)
                });
                if !embed_ranges.is_empty() {
                    embed_ranges.push('|');
                }
                embed_ranges.push_str(&(range_index + 1).to_string());
            } else {
                has_all_ranges = false;
            }
        }
        if has_all_ranges {
            embed_ranges = "9999".to_string();
        }
        let embedded_characters: String = embedded
            .into_iter()
            .filter(|c| {
                *c != '\u{00A0}' && (*c == '\t' || *c == '\n' || *c == '\r' || (*c as u32) >= 32)
            })
            .collect();
        font_counter += 1;
        let mut raw_attrs = converter.linkage_attrs(character_id);
        raw_attrs.insert("font".to_string(), info.name.clone());
        raw_attrs.insert("size".to_string(), "0".to_string());
        raw_attrs.insert("id".to_string(), font_counter.to_string());
        raw_attrs.insert("embedRanges".to_string(), embed_ranges);
        if !embedded_characters.is_empty() {
            raw_attrs.insert("embeddedCharacters".to_string(), embedded_characters);
        }
        // Project font file: the tag's own glyph outlines as TTF
        // (the `FontExporter` port), recorded as `fontFile` so the
        // XFL compiler resolves this family from the project
        // before any system font. The outlines are the only
        // authoritative copy when the family is not installed.
        if let Some(tag) = converter.swf.get_character(character_id)
            && let Some(font_ref) = font_tag_ref(tag)
            && let Some(bytes) = export_font_ttf(converter.swf, &font_ref)
        {
            let file_name = font_export_file_name(converter.swf, &font_ref);
            let project_path = format!("Fonts/{file_name}");
            converter.files.push((project_path.clone(), bytes));
            raw_attrs.insert("fontFile".to_string(), format!("LIBRARY/{project_path}"));
        }
        let _ = DEFAULT_FONT_NAME;
        items.push(FontItem {
            name: Some(converter.symbol_name(character_id, "Font")),
            raw_attrs,
        });
    }
    items
}
