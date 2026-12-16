//! Library-font dynamic text: a face matching a document
//! `DOMFontItem` (by name, or by stripped name for FFDec's
//! `*` import marker) publishes an embedded `DefineFont2`
//! for the authored subset — `embedRanges` 1-based indices
//! into the FFDec `character_ranges.txt` table plus the
//! literal `embeddedCharacters` — resolved from the item's
//! `font` family. Unsupported indices (the point-list
//! tables 7/8/9/11/12/13 and the 9999 sentinel), malformed
//! indices, an empty subset, a missing family, and glyphs
//! the resolved family lacks gate before emission.

use crate::xfl_sprite::Lowerer;
use std::collections::BTreeSet;

/// Spans for one supported `embedRanges` index (FFDec
/// `character_ranges.txt`, indices 1-based). The point-list
/// tables (7, 8, 9, 11, 12, 13) and 9999 are unsupported.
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

/// Authored embed subset for one library font, sorted:
/// `embedRanges` expansion ∪ `embeddedCharacters`.
/// `None` gates malformed/unsupported indices and the
/// empty subset (no evidenced default).
fn authored_embed_charset(item: &flex_xfl::FontItem) -> Option<Vec<char>> {
    let ranges = item.raw_attrs.get("embedRanges").map_or("", String::as_str);
    let mut set: BTreeSet<char> = BTreeSet::new();
    if !ranges.is_empty() {
        for token in ranges.split('|') {
            let token = token.trim();
            if token.is_empty() {
                return None;
            }
            let index: u32 = token.parse().ok()?;
            for (lo, hi) in embed_spans(index)? {
                for cp in lo..=hi {
                    set.insert(char::from_u32(cp)?);
                }
            }
        }
    }
    if let Some(extra) = item.raw_attrs.get("embeddedCharacters") {
        set.extend(extra.chars());
    }
    (!set.is_empty()).then(|| set.into_iter().collect())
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
        let charset = authored_embed_charset(item)?;
        let family = item.raw_attrs.get("font")?.trim();
        if family.is_empty() {
            return None;
        }
        let bytes = crate::xfl_static_text::resolve_font_bytes(family, bold, italic)?;
        let transcode =
            crate::font::transcode_font(&bytes, &crate::font::FontOptions::default(), &charset)
                .ok()?;
        if !transcode.set.missing.is_empty() {
            return None;
        }
        let id = self.alloc()?;
        let mut font =
            crate::font::to_swf_font(&transcode.set, swf::SwfStr::from_utf8_str(display_name), 2);
        font.id = id;
        self.font_ids.insert(key, id);
        self.defs.push(swf::Tag::DefineFont2(Box::new(font)));
        Some(id)
    }
}
