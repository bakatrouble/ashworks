//! Library-font dynamic text: a face matching a document
//! `DOMFontItem` (by name, or by stripped name for FFDec's
//! `*` import marker) publishes an embedded `DefineFont2`
//! for the authored subset — `embedRanges` 1-based indices
//! into the FFDec `character_ranges.txt` table (9999 =
//! all ranges) plus the literal `embeddedCharacters` —
//! resolved from the item's `font` family. Range glyphs
//! intersect the family (tables contain points no font
//! carries, e.g. U+0000); range sets with zero coverage,
//! `embeddedCharacters` the family lacks, malformed
//! indices, an empty subset, and a missing family gate
//! before emission.

use crate::xfl_sprite::Lowerer;
use std::collections::BTreeSet;

/// Spans for one `embedRanges` index 1..=25 (FFDec
/// `character_ranges.txt`, indices 1-based; the point-list
/// tables are generated in `xfl_font_ranges`). The 9999
/// all-ranges sentinel expands in `authored_embed_charset`.
fn embed_spans(index: u32) -> Option<Vec<(u32, u32)>> {
    const TAIL: [(u32, u32); 3] = [(0x2000, 0x206F), (0x20A0, 0x20CF), (0x2100, 0x2183)];
    let with_tail = |head: &[(u32, u32)]| -> Vec<(u32, u32)> {
        let mut spans = head.to_vec();
        spans.extend(TAIL);
        spans
    };
    Some(match index {
        1 => vec![(0x20, 0x20), (0x41, 0x5A)],
        2 => vec![(0x20, 0x20), (0x61, 0x7A)],
        3 => vec![(0x30, 0x39)],
        4 => vec![(0x20, 0x2F), (0x3A, 0x40), (0x5B, 0x60), (0x7B, 0x7E)],
        5 => vec![
            (0x20, 0x2F),
            (0x30, 0x39),
            (0x3A, 0x40),
            (0x41, 0x5A),
            (0x5B, 0x60),
            (0x61, 0x7A),
            (0x7B, 0x7E),
        ],
        6 => vec![
            (0x3000, 0x303F),
            (0x3041, 0x309F),
            (0x30A0, 0x30FF),
            (0xFF61, 0xFF9F),
        ],
        7 => crate::xfl_font_ranges::RANGE_7.to_vec(),
        8 => crate::xfl_font_ranges::RANGE_8.to_vec(),
        9 => crate::xfl_font_ranges::RANGE_9.to_vec(),
        10 => vec![
            (0x20, 0x7E),
            (0x1100, 0x11F9),
            (0x3000, 0x303F),
            (0x3131, 0x318E),
            (0x327F, 0x327F),
            (0xAC00, 0xD7A3),
            (0xFF01, 0xFF60),
        ],
        14 => vec![
            (0x3000, 0x303F),
            (0x3105, 0x312C),
            (0x31A0, 0x31BF),
            (0x4E00, 0x9FAF),
            (0xFF01, 0xFF60),
            (0xF900, 0xFAFF),
            (0x201C, 0x201D),
            (0x2018, 0x2019),
            (0x2014, 0x2014),
            (0x2026, 0x2026),
            (0xFFE5, 0xFFE5),
        ],
        11 => crate::xfl_font_ranges::RANGE_11.to_vec(),
        12 => crate::xfl_font_ranges::RANGE_12.to_vec(),
        13 => crate::xfl_font_ranges::RANGE_13.to_vec(),
        15 => vec![(0x0E01, 0x0E5B)],
        16 => vec![(0x0900, 0x097F)],
        17 => with_tail(&[(0x20, 0x20), (0xA1, 0xFF)]),
        18 => with_tail(&[(0x100, 0x1FF)]),
        19 => with_tail(&[(0x180, 0x24F)]),
        20 => with_tail(&[(0x1E00, 0x1EFF)]),
        21 => with_tail(&[(0x374, 0x3F2), (0x1F00, 0x1FFE)]),
        22 => with_tail(&[(0x400, 0x4CE)]),
        23 => vec![(0x530, 0x58F), (0xFB13, 0xFB17)],
        24 => vec![(0x600, 0x6FF), (0xFB50, 0xFDFF), (0xFE70, 0xFEFF)],
        25 => with_tail(&[(0x5B0, 0x5FF), (0xFB1D, 0xFB4F)]),
        _ => return None,
    })
}

/// Authored embed subset for one library font as sorted
/// (range-derived, `embeddedCharacters`) sets. `9999`
/// expands to every index 1..=25. `None` gates malformed
/// indices and the empty subset (no evidenced default).
fn authored_embed_charset(item: &flex_xfl::FontItem) -> Option<(BTreeSet<char>, BTreeSet<char>)> {
    let ranges = item.raw_attrs.get("embedRanges").map_or("", String::as_str);
    let mut range_set: BTreeSet<char> = BTreeSet::new();
    let add_spans = |index: u32, range_set: &mut BTreeSet<char>| -> Option<()> {
        for (lo, hi) in embed_spans(index)? {
            for cp in lo..=hi {
                range_set.insert(char::from_u32(cp)?);
            }
        }
        Some(())
    };
    if !ranges.is_empty() {
        for token in ranges.split('|') {
            let token = token.trim();
            if token.is_empty() {
                return None;
            }
            let index: u32 = token.parse().ok()?;
            if index == 9999 {
                for idx in 1..=25 {
                    add_spans(idx, &mut range_set)?;
                }
            } else {
                add_spans(index, &mut range_set)?;
            }
        }
    }
    let extra_set: BTreeSet<char> = item
        .raw_attrs
        .get("embeddedCharacters")
        .map_or_else(BTreeSet::new, |extra| extra.chars().collect());
    (!range_set.is_empty() || !extra_set.is_empty()).then_some((range_set, extra_set))
}

impl<'a> Lowerer<'a> {
    /// Embedded font character for a library-font dynamic
    /// face: system bytes by the item's `font` family +
    /// run style, glyphs for the authored subset, tag
    /// named by the library item name. Deduped by
    /// (name, bold, italic) alongside device fonts.
    pub(crate) fn library_font_char(
        &mut self,
        item: &'a flex_xfl::FontItem,
        display_name: &'a str,
        bold: bool,
        italic: bool,
    ) -> Option<u16> {
        let key = (display_name.to_string(), bold, italic);
        if let Some(id) = self.font_ids.get(&key) {
            return Some(*id);
        }
        let (range_set, extra_set) = authored_embed_charset(item)?;
        let mut charset_set = range_set.clone();
        charset_set.extend(&extra_set);
        let charset: Vec<char> = charset_set.into_iter().collect();
        let family = item.raw_attrs.get("font")?.trim();
        if family.is_empty() {
            return None;
        }
        let bytes = crate::xfl_static_text::resolve_font_bytes(family, bold, italic)?;
        let transcode = flex_media::font::transcode_font(
            &bytes,
            &flex_media::font::FontOptions::default(),
            &charset,
        )
        .ok()?;
        // Range glyphs intersect the family (the tables
        // contain points no font carries); a range set with
        // zero coverage, or any authored embeddedCharacter
        // the family lacks, gates before emission.
        if transcode.set.missing.iter().any(|c| extra_set.contains(c)) {
            return None;
        }
        let found: BTreeSet<char> = transcode.set.glyphs.iter().map(|g| g.character).collect();
        if !range_set.is_empty() && found.is_disjoint(&range_set) {
            return None;
        }
        let id = self.alloc()?;
        let mut font = flex_media::font::to_swf_font(
            &transcode.set,
            swf::SwfStr::from_utf8_str(display_name),
            2,
        );
        font.id = id;
        self.font_ids.insert(key, id);
        self.defs.push(swf::Tag::DefineFont2(Box::new(font)));
        Some(id)
    }
}
