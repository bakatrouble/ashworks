#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Static text lowering: static text -> embedded-glyph
//! `DefineFont2` + `DefineText2` (per-run records; explicit
//! newlines lay out lines in `xfl_static_layout`).
//! Fonts resolve from project font files first, then system
//! fonts; unresolved faces/glyphs gate with a diagnostic.
//! Record advance = font-tag advance scaled by `height / 1024`.

use crate::xfl_sprite::Lowerer;
pub(crate) use crate::xfl_static_font::{
    dynamic_align, fmt_points, resolve_font_bytes, run_flag, textformat_attrs,
};
use std::collections::{BTreeSet, HashMap};

/// Cache key: authored face, style flags, exact charset.
pub(crate) type StaticFontKey = (String, bool, bool, Vec<char>);

/// Shared embedded-font key: authored face + style
/// flags (charset grows append-only in place).
pub(crate) type SharedFontKey = (String, bool, bool);

/// Per-char (glyph index, advance in 1024-EM tag units).
type GlyphMap = HashMap<char, (u32, u16)>;

/// Layout data extracted from one resolved font face.
#[derive(Clone)]
pub(crate) struct FontData {
    pub(crate) glyphs: GlyphMap,
    pub(crate) ascent: u16,
    pub(crate) descent: u16,
}

/// One embedded shared font as cached on the
/// `Lowerer`: one per (face, style) across static
/// and dynamic text, glyphs appended in place.
#[derive(Clone)]
pub(crate) struct EmbeddedFont {
    pub(crate) id: u16,
    pub(crate) data: FontData,
}

/// A font planned for emission: allocated id + layout data.
#[derive(Clone)]
pub(crate) struct FontEntry {
    pub(crate) id: u16,
    pub(crate) data: FontData,
}

/// Paragraph alignment for one planned run segment.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum StaticAlign {
    Left,
    Center,
    Right,
    Justify,
}

/// One validated static run segment awaiting its records.
pub(crate) struct Plan {
    pub(crate) key: StaticFontKey,
    pub(crate) height: i32,
    pub(crate) color: swf::Color,
    pub(crate) chars: Vec<char>,
    pub(crate) align: StaticAlign,
    pub(crate) leading_twips: i32,
    /// Per-glyph tracking (`letterSpacing` attr, twips).
    pub(crate) letter_spacing_twips: i32,
    pub(crate) left_margin: i32,
    pub(crate) right_margin: i32,
    pub(crate) indent_twips: i32,
}

/// Round a font-unit metric to `DefineFont2` tag units
/// (mirrors `to_swf_font` layout scaling).
fn scaled_tag(value: i16, units_per_em: u16) -> u16 {
    let scale = 1024.0 / f32::from(units_per_em);
    (f32::from(value) * scale).round().clamp(0.0, 65535.0) as u16
}

/// Merge run charsets per (face, style) into embed keys.
fn merged_keys(lines: &[crate::xfl_static_layout::LinePlan]) -> Vec<StaticFontKey> {
    let mut keys: Vec<StaticFontKey> = Vec::new();
    for plan in lines.iter().flat_map(|l| &l.plans) {
        let found = keys
            .iter_mut()
            .find(|k| k.0 == plan.key.0 && k.1 == plan.key.1 && k.2 == plan.key.2);
        match found {
            Some(key) => {
                let set: BTreeSet<char> = key.3.iter().chain(&plan.key.3).copied().collect();
                key.3 = set.into_iter().collect();
            }
            None => keys.push(plan.key.clone()),
        }
    }
    keys
}

/// Rewrite each run's key to its merged-charset key.
fn remap_keys(
    lines: &mut [crate::xfl_static_layout::LinePlan],
    keys: &[StaticFontKey],
) -> Option<()> {
    for plan in lines.iter_mut().flat_map(|l| &mut l.plans) {
        let merged = keys
            .iter()
            .find(|k| k.0 == plan.key.0 && k.1 == plan.key.1 && k.2 == plan.key.2)?
            .clone();
        plan.key = merged;
    }
    Some(())
}

/// Layout data for one transcoded set (glyph indices
/// in set order).
pub(crate) fn font_data_from_set(set: &ash_media::FontGlyphSet) -> FontData {
    let glyphs = set
        .glyphs
        .iter()
        .enumerate()
        .map(|(i, g)| {
            (
                g.character,
                (
                    i as u32,
                    ash_media::font::advance_tag_units(g, set.units_per_em, false),
                ),
            )
        })
        .collect();
    FontData {
        glyphs,
        ascent: scaled_tag(set.ascender, set.units_per_em),
        descent: scaled_tag(set.descender.abs(), set.units_per_em),
    }
}

impl<'a> Lowerer<'a> {
    /// Create the shared embedded font for one
    /// (face, style): emit its tag, register it in the
    /// shared cache and the device dedupe map.
    pub(crate) fn create_shared_font(
        &mut self,
        skey: &SharedFontKey,
        id: u16,
        set: &ash_media::FontGlyphSet,
    ) -> FontEntry {
        // Tag name must outlive the Lowerer (`'a`):
        // leaked once per shared font (bounded).
        let name: &'a str = Box::leak(skey.0.clone().into_boxed_str());
        let mut font = ash_media::font::to_swf_font(set, swf::SwfStr::from_utf8_str(name), 2);
        font.id = id;
        self.defs.push(swf::Tag::DefineFont2(Box::new(font)));
        let data = font_data_from_set(set);
        self.shared_fonts.insert(
            skey.clone(),
            EmbeddedFont {
                id,
                data: data.clone(),
            },
        );
        self.font_ids.insert(skey.clone(), id);
        FontEntry { id, data }
    }

    /// Append a transcoded set's new glyphs to the
    /// shared font in place (existing indices stable),
    /// updating the cached layout data. Chars already
    /// present (the always-space) are skipped.
    pub(crate) fn append_shared_font(
        &mut self,
        skey: &SharedFontKey,
        set: &ash_media::FontGlyphSet,
    ) -> Option<FontEntry> {
        let id = self.shared_fonts.get(skey)?.id;
        // Only the packed glyphs survive; the name is
        // discarded with the temporary font.
        let packed = ash_media::font::to_swf_font(set, swf::SwfStr::from_utf8_str(""), 2);
        let mut appended: Vec<swf::Glyph> = Vec::new();
        {
            let entry = self.shared_fonts.get_mut(skey)?;
            let mut next_index = entry.data.glyphs.len() as u32;
            for glyph in packed.glyphs {
                let ch = char::from_u32(u32::from(glyph.code))?;
                if entry.data.glyphs.contains_key(&ch) {
                    continue;
                }
                entry.data.glyphs.insert(ch, (next_index, glyph.advance));
                next_index += 1;
                appended.push(glyph);
            }
        }
        if !appended.is_empty() {
            for tag in &mut self.defs {
                if let swf::Tag::DefineFont2(font) = tag
                    && font.id == id
                {
                    font.glyphs.extend(appended);
                    break;
                }
            }
        }
        let shared = self.shared_fonts.get(skey)?;
        Some(FontEntry {
            id,
            data: shared.data.clone(),
        })
    }
}

/// Scaled (ascent, descent) for bounds at one run's height.
pub(crate) fn scaled_metrics(data: &FontData, height: i32) -> (i32, i32) {
    let scale = |value: u16| (f64::from(value) * f64::from(height) / 1024.0).round() as i32;
    (scale(data.ascent), scale(data.descent))
}

/// Text-element outcome: a lowered character. The outer
/// `Option` at call sites is the document gate (unresolved
/// faces gate with a recorded diagnostic, never drop).
pub(crate) enum TextChar {
    /// Character id emitted.
    Char(u16),
}

impl<'a> Lowerer<'a> {
    fn prepare_static_fonts(
        &mut self,
        keys: &[StaticFontKey],
    ) -> Option<HashMap<StaticFontKey, FontEntry>> {
        let project_fonts = self.project_font_map();
        let (synthetic, fresh) = self.transcode_static_fonts(keys, &project_fonts)?;
        self.publish_static_fonts(&synthetic, &fresh)?;
        keys.iter()
            .map(|key| {
                let skey: SharedFontKey = (key.0.clone(), key.1, key.2);
                let shared = self.shared_fonts.get(&skey)?;
                Some((
                    key.clone(),
                    FontEntry {
                        id: shared.id,
                        data: shared.data.clone(),
                    },
                ))
            })
            .collect()
    }

    fn transcode_static_fonts(
        &mut self,
        keys: &[StaticFontKey],
        project_fonts: &HashMap<String, Vec<u8>>,
    ) -> Option<(
        Vec<StaticFontKey>,
        HashMap<StaticFontKey, ash_media::FontGlyphSet>,
    )> {
        let mut planned: HashMap<SharedFontKey, BTreeSet<char>> = HashMap::new();
        let mut synthetic: Vec<StaticFontKey> = Vec::new();
        for key in keys {
            let skey: SharedFontKey = (key.0.clone(), key.1, key.2);
            let have = planned.entry(skey.clone()).or_insert_with(|| {
                self.shared_fonts
                    .get(&skey)
                    .map_or_else(BTreeSet::new, |font| {
                        font.data.glyphs.keys().copied().collect()
                    })
            });
            let missing: Vec<char> = key
                .3
                .iter()
                .copied()
                .filter(|character| !have.contains(character))
                .collect();
            have.extend(key.3.iter().copied());
            if !missing.is_empty() {
                synthetic.push((key.0.clone(), key.1, key.2, missing));
            }
        }
        let fresh = match crate::xfl_static_fresh::transcode_fresh(&synthetic, project_fonts) {
            crate::xfl_static_fresh::FreshFonts::Ready(fresh) => fresh,
            crate::xfl_static_fresh::FreshFonts::Gate(face) => {
                self.note_font_gate(format!("unresolved font family '{face}' for static text"));
                return None;
            }
        };
        Some((synthetic, fresh))
    }

    fn publish_static_fonts(
        &mut self,
        synthetic: &[StaticFontKey],
        fresh: &HashMap<StaticFontKey, ash_media::FontGlyphSet>,
    ) -> Option<()> {
        let mut creation_ids: HashMap<SharedFontKey, u16> = HashMap::new();
        let mut next_id = self.next_id;
        for key in synthetic {
            let skey: SharedFontKey = (key.0.clone(), key.1, key.2);
            if !self.shared_fonts.contains_key(&skey) && !creation_ids.contains_key(&skey) {
                creation_ids.insert(skey, next_id);
                next_id = next_id.checked_add(1)?;
            }
        }
        let text_id = next_id;
        self.next_id = next_id.checked_add(1)?;
        let mut created: std::collections::HashSet<SharedFontKey> =
            std::collections::HashSet::new();
        for key in synthetic {
            let set = fresh.get(key)?;
            let skey: SharedFontKey = (key.0.clone(), key.1, key.2);
            if created.contains(&skey) || !creation_ids.contains_key(&skey) {
                self.append_shared_font(&skey, set)?;
            } else {
                let id = creation_ids.get(&skey).copied()?;
                self.create_shared_font(&skey, id, set);
                created.insert(skey);
            }
        }
        self.next_id = text_id;
        Some(())
    }

    /// Lower static text to `DefineText2` over embedded
    /// `DefineFont2` glyphs (see module doc). Fonts embed before
    /// the text tag; every gate fires before any tag is emitted.
    /// Returns `None` to gate the document, `Some(Char(id))`
    /// with the text char.
    ///
    /// Resolution order per face: project-exported outlines
    /// (`DOMFontItem` `fontFile` entries), then system fonts.
    /// Unresolved faces and missing glyphs gate the document
    /// with a recorded diagnostic — no silent drop or
    /// substitution (a missing family is a project defect).
    pub(crate) fn static_text_char(&mut self, data: &'a ash_xfl::TextData) -> Option<TextChar> {
        let mut lines = crate::xfl_static_layout::plan_lines(data)?;
        let keys = merged_keys(&lines);
        remap_keys(&mut lines, &keys)?;
        let fonts = self.prepare_static_fonts(&keys)?;
        let (max_ascent, max_descent) = Self::static_text_metrics(&lines, &fonts)?;
        let box_width = (data.width * 20.0).round() as i32;
        let (mut records, x_min, x_max, y_extent) =
            crate::xfl_static_layout::build_line_records(&lines, &fonts, max_ascent, box_width)?;
        let left_twips = data
            .raw_attrs
            .get("left")
            .and_then(|value| value.parse::<f64>().ok())
            .map_or(0, |value| (value * 20.0).round() as i32);
        shift_record_offsets(&mut records, left_twips)?;
        let x_min = x_min.checked_add(left_twips)?;
        let x_max = x_max.checked_add(left_twips)?;
        let text_id = self.alloc()?;
        self.defs.push(swf::Tag::DefineText2(Box::new(swf::Text {
            id: text_id,
            bounds: swf::Rectangle {
                x_min: swf::Twips::new(x_min),
                x_max: swf::Twips::new(x_max),
                y_min: swf::Twips::new(-max_ascent),
                y_max: swf::Twips::new(max_descent.checked_add(y_extent)?),
            },
            matrix: swf::Matrix::default(),
            records,
        })));
        Some(TextChar::Char(text_id))
    }

    fn static_text_metrics(
        lines: &[crate::xfl_static_layout::LinePlan],
        fonts: &HashMap<StaticFontKey, FontEntry>,
    ) -> Option<(i32, i32)> {
        let mut max_ascent = 0;
        let mut max_descent = 0;
        for plan in lines.iter().flat_map(|line| &line.plans) {
            let (ascent, descent) = scaled_metrics(&fonts.get(&plan.key)?.data, plan.height);
            max_ascent = max_ascent.max(ascent);
            max_descent = max_descent.max(descent);
        }
        Some((max_ascent, max_descent))
    }
}

/// Shift every record's x offset by `shift` twips (the
/// element `left` text-matrix translate; see call site).
fn shift_record_offsets(records: &mut [swf::TextRecord], shift: i32) -> Option<()> {
    if shift == 0 {
        return Some(());
    }
    for record in records {
        if let Some(x) = record.x_offset {
            record.x_offset = Some(swf::Twips::new(x.get().checked_add(shift)?));
        }
    }
    Some(())
}
