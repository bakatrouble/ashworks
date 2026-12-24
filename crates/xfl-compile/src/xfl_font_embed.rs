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
fn authored_embed_charset(item: &ash_xfl::FontItem) -> Option<(BTreeSet<char>, BTreeSet<char>)> {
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
    /// Font gate diagnostic recorded at the first unresolved
    /// face (surfaced by the document-lowering report path).
    #[must_use]
    pub fn font_gate_reason(&self) -> Option<&str> {
        self.font_gate_reason.as_deref()
    }

    /// Record the first font gate reason.
    pub(crate) fn note_font_gate(&mut self, reason: String) {
        if self.font_gate_reason.is_none() {
            self.font_gate_reason = Some(reason);
        }
    }

    /// Project font bytes for a library item: its `fontFile`
    /// entry (exported glyph outlines) read through the package
    /// file resolver, cached by path. `None` when the item
    /// carries no project font or the entry is missing.
    pub(crate) fn project_font_bytes(&mut self, item: &ash_xfl::FontItem) -> Option<Vec<u8>> {
        let path = item.raw_attrs.get("fontFile")?.trim();
        self.project_font_bytes_for_path(path)
    }

    /// Project font bytes by package-relative `fontFile` path,
    /// cached by path (see [`Self::project_font_bytes`]).
    pub(crate) fn project_font_bytes_for_path(&mut self, path: &str) -> Option<Vec<u8>> {
        if path.is_empty() {
            return None;
        }
        if let Some(bytes) = self.project_fonts.get(path) {
            return Some(bytes.clone());
        }
        let bytes = self.file_resolver.as_ref().and_then(|read| read(path))?;
        self.project_fonts.insert(path.to_string(), bytes.clone());
        Some(bytes)
    }

    /// Font bytes for a run face: project-exported outlines
    /// for the matching library item first, then system fonts
    /// by family. No fallback substitution beyond that order.
    pub(crate) fn font_bytes_for(
        &mut self,
        face: &str,
        bold: bool,
        italic: bool,
    ) -> Option<Vec<u8>> {
        let stripped = face.strip_suffix('*').unwrap_or(face);
        if let Some(item) = self.library_fonts.get(stripped).copied()
            && let Some(bytes) = self.project_font_bytes(item)
        {
            return Some(bytes);
        }
        // Family-name match (runs carry the family, items are
        // keyed by item name): scan for a project font whose
        // item `font` family equals the face.
        let item = self.library_fonts.values().copied().find(|item| {
            item.raw_attrs
                .get("font")
                .is_some_and(|f| f.trim() == stripped)
        });
        if let Some(item) = item
            && let Some(bytes) = self.project_font_bytes(item)
        {
            return Some(bytes);
        }
        crate::xfl_static_text::resolve_font_bytes(face, bold, italic)
    }

    /// Project font bytes keyed by library item name and by
    /// `font` family (runs carry the family in FFDec output),
    /// read through the package resolver for every item with
    /// a `fontFile` entry.
    pub(crate) fn project_font_map(&mut self) -> std::collections::HashMap<String, Vec<u8>> {
        let mut wanted: Vec<(Vec<String>, String)> = Vec::new();
        for (name, item) in &self.library_fonts {
            if let Some(path) = item.raw_attrs.get("fontFile") {
                let mut faces = vec![name.clone()];
                if let Some(family) = item.raw_attrs.get("font") {
                    faces.push(family.trim().to_string());
                }
                wanted.push((faces, path.trim().to_string()));
            }
        }
        let mut fonts: std::collections::HashMap<String, Vec<u8>> =
            std::collections::HashMap::new();
        for (faces, path) in &wanted {
            if let Some(bytes) = self.project_font_bytes_for_path(path) {
                for face in faces {
                    fonts.insert(face.clone(), bytes.clone());
                }
            }
        }
        fonts
    }

    /// Embedded font character for a library-font dynamic
    /// face: system bytes by the item's `font` family +
    /// run style, glyphs for the authored subset, tag
    /// named by the library item name. Shares the one
    /// embedded font per (name, bold, italic) with
    /// static text: a fuller charset appends missing
    /// glyphs in place instead of shadowing by name.
    pub(crate) fn library_font_char(
        &mut self,
        item: &'a ash_xfl::FontItem,
        display_name: &'a str,
        bold: bool,
        italic: bool,
    ) -> Option<u16> {
        let key: crate::xfl_static_text::SharedFontKey = (display_name.to_string(), bold, italic);
        let Some((range_set, extra_set)) = authored_embed_charset(item) else {
            self.note_font_gate(format!(
                "library font '{display_name}' has no embeddable charset"
            ));
            return None;
        };
        let mut charset_set = range_set.clone();
        charset_set.extend(&extra_set);
        let charset: Vec<char> = charset_set.into_iter().collect();
        let family = item.raw_attrs.get("font")?.trim();
        if family.is_empty() {
            self.note_font_gate(format!("library font '{display_name}' has no family name"));
            return None;
        }
        let Some(bytes) = self.font_bytes_for(family, bold, italic) else {
            self.note_font_gate(format!(
                "unresolved font family '{family}' for library font '{display_name}'"
            ));
            return None;
        };
        if let Some(shared_id) = self.shared_fonts.get(&key).map(|f| f.id) {
            let missing: Vec<char> = charset
                .iter()
                .copied()
                .filter(|c| {
                    !self
                        .shared_fonts
                        .get(&key)
                        .is_some_and(|f| f.data.glyphs.contains_key(c))
                })
                .collect();
            if missing.is_empty() {
                return Some(shared_id);
            }
            let Ok(transcode) = ash_media::font::transcode_font(
                &bytes,
                &ash_media::font::FontOptions::default(),
                &missing,
            ) else {
                self.note_font_gate(format!(
                    "font transcoding failed for library font '{display_name}'"
                ));
                return None;
            };
            if let Some(missing_ch) = transcode.set.missing.iter().find(|c| extra_set.contains(c)) {
                self.note_font_gate(format!(
                    "library font '{display_name}' lacks authored glyph '{missing_ch}'"
                ));
                return None;
            }
            self.append_shared_font(&key, &transcode.set)?;
            return Some(shared_id);
        }
        let Ok(transcode) = ash_media::font::transcode_font(
            &bytes,
            &ash_media::font::FontOptions::default(),
            &charset,
        ) else {
            self.note_font_gate(format!(
                "font transcoding failed for library font '{display_name}'"
            ));
            return None;
        };
        // Range glyphs intersect the family (the tables
        // contain points no font carries); a range set with
        // zero coverage, or any authored embeddedCharacter
        // the family lacks, gates before emission.
        if let Some(missing) = transcode.set.missing.iter().find(|c| extra_set.contains(c)) {
            self.note_font_gate(format!(
                "library font '{display_name}' lacks authored glyph '{missing}'"
            ));
            return None;
        }
        let found: BTreeSet<char> = transcode.set.glyphs.iter().map(|g| g.character).collect();
        if !range_set.is_empty() && found.is_disjoint(&range_set) {
            self.note_font_gate(format!(
                "library font '{display_name}' covers none of its embed ranges"
            ));
            return None;
        }
        let id = self.alloc()?;
        self.create_shared_font(&key, id, &transcode.set);
        Some(id)
    }
}
