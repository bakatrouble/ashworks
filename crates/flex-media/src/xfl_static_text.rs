#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Static text lowering: static text -> embedded-glyph
//! `DefineFont2` + `DefineText2` (per-run records, sequential pen).
//! Fonts resolve from system fonts (Flash generics via fontdb,
//! named faces case-insensitively); unresolved faces, newlines,
//! non-left alignment and missing glyphs gate before emission.
//! Record advance = font-tag advance scaled by `height / 1024`.

use crate::xfl_sprite::Lowerer;
use std::collections::{BTreeSet, HashMap};
use usvg::fontdb::{Family, Query, Stretch, Style, Weight};

/// Cache key: authored face, style flags, exact charset.
pub(crate) type StaticFontKey = (String, bool, bool, Vec<char>);

/// Per-char (glyph index, advance in 1024-EM tag units).
type GlyphMap = HashMap<char, (u32, u16)>;

/// Layout data extracted from one resolved font face.
#[derive(Clone)]
struct FontData {
    glyphs: GlyphMap,
    ascent: u16,
    descent: u16,
}

/// One embedded static font as cached on the `Lowerer`.
#[derive(Clone)]
pub(crate) struct EmbeddedFont {
    pub(crate) id: u16,
    data: FontData,
}

/// A font planned for emission: allocated id + layout data.
#[derive(Clone)]
struct FontEntry {
    id: u16,
    data: FontData,
}

/// One validated static run awaiting its records.
struct Plan<'a> {
    face: &'a str,
    key: StaticFontKey,
    height: i32,
    color: swf::Color,
    chars: Vec<char>,
}

/// Round a font-unit metric to `DefineFont2` tag units
/// (mirrors `to_swf_font` layout scaling).
fn scaled_tag(value: i16, units_per_em: u16) -> u16 {
    let scale = 1024.0 / f32::from(units_per_em);
    (f32::from(value) * scale).round().clamp(0.0, 65535.0) as u16
}

/// Raw font bytes: Flash generics resolve via fontdb generic
/// families (`FLEX_SYSTEM_FONT_DIRS` honored) with common family
/// names as fallback; named faces match case-insensitively.
pub(crate) fn resolve_font_bytes(face: &str, bold: bool, italic: bool) -> Option<Vec<u8>> {
    if !matches!(face, "_sans" | "_serif" | "_typewriter") {
        return crate::font::find_system_font(face, bold, italic).map(|hit| hit.bytes);
    }
    let dirs: Vec<std::path::PathBuf> = match std::env::var("FLEX_SYSTEM_FONT_DIRS") {
        Ok(dirs) if !dirs.is_empty() => dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from)
            .collect(),
        _ => Vec::new(),
    };
    let mut db = usvg::fontdb::Database::new();
    if dirs.is_empty() {
        db.load_system_fonts();
    } else {
        for dir in &dirs {
            db.load_fonts_dir(dir);
        }
    }
    let family = match face {
        "_serif" => Family::Serif,
        "_typewriter" => Family::Monospace,
        _ => Family::SansSerif,
    };
    let id = db.query(&Query {
        families: &[family],
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    });
    if let Some(bytes) = id.and_then(|id| face_bytes(&db, id)) {
        return Some(bytes);
    }
    let candidates: &[&str] = match face {
        "_serif" => &[
            "Times New Roman",
            "DejaVu Serif",
            "Liberation Serif",
            "Noto Serif",
        ],
        "_typewriter" => &[
            "Courier New",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Noto Sans Mono",
        ],
        _ => &[
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
        ],
    };
    candidates
        .iter()
        .find_map(|c| crate::font::find_system_font_in(&dirs, c, bold, italic).map(|h| h.bytes))
}

/// Font file bytes for one face in `db` (mirrors `find_system_font_in`).
fn face_bytes(db: &usvg::fontdb::Database, id: usvg::fontdb::ID) -> Option<Vec<u8>> {
    match &db.face(id)?.source {
        usvg::fontdb::Source::Binary(data) | usvg::fontdb::Source::SharedFile(_, data) => {
            Some(data.as_ref().as_ref().to_vec())
        }
        usvg::fontdb::Source::File(path) => std::fs::read(path).ok(),
    }
}

/// Run height (twips): `size`*20, else `bitmapSize`, else 240.
fn run_height(run: &flex_xfl::TextRun) -> Option<i32> {
    let height = match (run.size, run.bitmap_size) {
        (Some(size), _) => (size * 20.0).round(),
        (None, Some(bitmap)) => bitmap.round(),
        (None, None) => 240.0,
    };
    (height > 0.0 && height <= f64::from(u16::MAX)).then_some(height as i32)
}

fn run_color(run: &flex_xfl::TextRun) -> swf::Color {
    run.fill_color
        .as_deref()
        .and_then(crate::xfl::parse_color)
        .map_or(swf::Color::BLACK, |(r, g, b)| swf::Color {
            r,
            g,
            b,
            a: 255,
        })
}

pub(crate) fn run_flag(run: &flex_xfl::TextRun, name: &str) -> bool {
    run.raw_attrs.get(name).is_some_and(|v| v == "true")
}

/// One run's gate conditions: no newlines, left alignment only.
fn validate_run(run: &flex_xfl::TextRun) -> Option<()> {
    if run.characters.contains(['\n', '\r']) {
        return None;
    }
    matches!(run.alignment.as_deref(), None | Some("left")).then_some(())
}

/// Validate runs and plan records (empty runs skipped).
fn plan_runs(data: &flex_xfl::TextData) -> Option<Vec<Plan<'_>>> {
    let mut plans = Vec::new();
    for run in &data.runs {
        if run.characters.is_empty() {
            continue;
        }
        validate_run(run)?;
        let face = run.face.as_deref()?;
        let chars: Vec<char> = run.characters.chars().collect();
        let charset: Vec<char> = chars
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        plans.push(Plan {
            face,
            key: (
                face.to_string(),
                run_flag(run, "bold"),
                run_flag(run, "italic"),
                charset,
            ),
            height: run_height(run)?,
            color: run_color(run),
            chars,
        });
    }
    (!plans.is_empty()).then_some(plans)
}

/// Merge run charsets per (face, style) into embed keys.
fn merged_keys(plans: &[Plan<'_>]) -> Vec<StaticFontKey> {
    let mut keys: Vec<StaticFontKey> = Vec::new();
    for plan in plans {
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
fn remap_keys(plans: &mut [Plan<'_>], keys: &[StaticFontKey]) -> Option<()> {
    for plan in plans {
        let merged = keys
            .iter()
            .find(|k| k.0 == plan.key.0 && k.1 == plan.key.1 && k.2 == plan.key.2)?
            .clone();
        plan.key = merged;
    }
    Some(())
}

/// Resolve + transcode every uncached font; any unresolved face
/// or missing glyph gates the whole element.
fn transcode_fresh(
    keys: &[StaticFontKey],
    cache: &HashMap<StaticFontKey, EmbeddedFont>,
) -> Option<HashMap<StaticFontKey, crate::FontGlyphSet>> {
    let mut fresh = HashMap::new();
    for key in keys {
        if cache.contains_key(key) {
            continue;
        }
        let bytes = resolve_font_bytes(&key.0, key.1, key.2)?;
        let transcode =
            crate::font::transcode_font(&bytes, &crate::font::FontOptions::default(), &key.3)
                .ok()?;
        if !transcode.set.missing.is_empty() {
            return None;
        }
        fresh.insert(key.clone(), transcode.set);
    }
    Some(fresh)
}

/// Layout data for one key (cached clone or fresh build).
fn font_data(
    key: &StaticFontKey,
    fresh: &HashMap<StaticFontKey, crate::FontGlyphSet>,
    cache: &HashMap<StaticFontKey, EmbeddedFont>,
) -> Option<FontData> {
    if let Some(font) = cache.get(key) {
        return Some(font.data.clone());
    }
    let set = fresh.get(key)?;
    let glyphs = set
        .glyphs
        .iter()
        .enumerate()
        .map(|(i, g)| {
            (
                g.character,
                (
                    i as u32,
                    crate::font::advance_tag_units(g, set.units_per_em, false),
                ),
            )
        })
        .collect();
    Some(FontData {
        glyphs,
        ascent: scaled_tag(set.ascender, set.units_per_em),
        descent: scaled_tag(set.descender.abs(), set.units_per_em),
    })
}

/// Scaled (ascent, descent) for bounds at one run's height.
fn scaled_metrics(data: &FontData, height: i32) -> (i32, i32) {
    let scale = |value: u16| (f64::from(value) * f64::from(height) / 1024.0).round() as i32;
    (scale(data.ascent), scale(data.descent))
}

/// Build the glyph records (chunks of at most 255 glyphs) and
/// the total pen width; `baseline` is the y offset from the
/// bounds top shared by every record.
fn build_records(
    plans: &[Plan<'_>],
    fonts: &HashMap<StaticFontKey, FontEntry>,
    baseline: i32,
) -> Option<(Vec<swf::TextRecord>, i32)> {
    let mut records = Vec::new();
    let mut pen: i32 = 0;
    for plan in plans {
        let entry = fonts.get(&plan.key)?;
        let mut entries: Vec<swf::GlyphEntry> = Vec::with_capacity(plan.chars.len());
        for ch in &plan.chars {
            let (index, advance_tag) = entry.data.glyphs.get(ch)?;
            let advance =
                (f64::from(*advance_tag) * f64::from(plan.height) / 1024.0).round() as i32;
            entries.push(swf::GlyphEntry {
                index: *index,
                advance,
            });
        }
        for chunk in entries.chunks(255) {
            let chunk_advance: i32 = chunk.iter().map(|g| g.advance).sum();
            records.push(swf::TextRecord {
                font_id: Some(entry.id),
                color: Some(plan.color),
                x_offset: Some(swf::Twips::new(pen)),
                y_offset: Some(swf::Twips::new(baseline)),
                height: Some(swf::Twips::new(plan.height)),
                glyphs: chunk.to_vec(),
            });
            pen = pen.checked_add(chunk_advance)?;
        }
    }
    Some((records, pen))
}

impl<'a> Lowerer<'a> {
    /// Lower static text to `DefineText2` over embedded
    /// `DefineFont2` glyphs (see module doc). Fonts embed before
    /// the text tag; every gate fires before any tag is emitted.
    pub(crate) fn static_text_char(&mut self, data: &'a flex_xfl::TextData) -> Option<u16> {
        let mut plans = plan_runs(data)?;
        let keys = merged_keys(&plans);
        remap_keys(&mut plans, &keys)?;
        let fresh = transcode_fresh(&keys, &self.static_fonts)?;
        let mut fonts: HashMap<StaticFontKey, FontEntry> = keys
            .iter()
            .map(|key| {
                Some((
                    key.clone(),
                    FontEntry {
                        id: self.static_fonts.get(key).map_or(0, |f| f.id),
                        data: font_data(key, &fresh, &self.static_fonts)?,
                    },
                ))
            })
            .collect::<Option<HashMap<_, _>>>()?;
        // Allocate ids: fresh fonts first, then the text char.
        let base = self.next_id;
        let total = u16::try_from(fresh.len() + 1).ok()?;
        self.next_id = base.checked_add(total)?;
        let mut next_fresh = base;
        for key in &keys {
            if fresh.contains_key(key) {
                fonts.get_mut(key)?.id = next_fresh;
                next_fresh = next_fresh.checked_add(1)?;
            }
        }
        let text_id = base.checked_add(total - 1)?;
        let mut max_ascent: i32 = 0;
        let mut max_descent: i32 = 0;
        for plan in &plans {
            let (ascent, descent) = scaled_metrics(&fonts.get(&plan.key)?.data, plan.height);
            max_ascent = max_ascent.max(ascent);
            max_descent = max_descent.max(descent);
        }
        let (records, pen) = build_records(&plans, &fonts, max_ascent)?;
        for key in &keys {
            if let Some(set) = fresh.get(key) {
                let entry = fonts.get(key)?.clone();
                let name = plans.iter().find(|p| p.key == *key).map(|p| p.face)?;
                let mut font = crate::font::to_swf_font(set, swf::SwfStr::from_utf8_str(name), 2);
                font.id = entry.id;
                self.defs.push(swf::Tag::DefineFont2(Box::new(font)));
                self.static_fonts.insert(
                    key.clone(),
                    EmbeddedFont {
                        id: entry.id,
                        data: entry.data,
                    },
                );
            }
        }
        self.defs.push(swf::Tag::DefineText2(Box::new(swf::Text {
            id: text_id,
            bounds: swf::Rectangle {
                x_min: swf::Twips::ZERO,
                x_max: swf::Twips::new(pen),
                y_min: swf::Twips::new(-max_ascent),
                y_max: swf::Twips::new(max_descent),
            },
            matrix: swf::Matrix::default(),
            records,
        })));
        Some(text_id)
    }
}
