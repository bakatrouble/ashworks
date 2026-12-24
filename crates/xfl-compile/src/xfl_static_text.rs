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
use std::collections::{BTreeSet, HashMap};
use usvg::fontdb::{Family, Query, Stretch, Style, Weight};

/// Cache key: authored face, style flags, exact charset.
pub(crate) type StaticFontKey = (String, bool, bool, Vec<char>);

/// Per-char (glyph index, advance in 1024-EM tag units).
type GlyphMap = HashMap<char, (u32, u16)>;

/// Layout data extracted from one resolved font face.
#[derive(Clone)]
pub(crate) struct FontData {
    pub(crate) glyphs: GlyphMap,
    pub(crate) ascent: u16,
    pub(crate) descent: u16,
}

/// One embedded static font as cached on the `Lowerer`.
#[derive(Clone)]
pub(crate) struct EmbeddedFont {
    pub(crate) id: u16,
    data: FontData,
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
pub(crate) struct Plan<'a> {
    pub(crate) face: &'a str,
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

/// Raw font bytes: Flash generics resolve via fontdb generic
/// families (`FLEX_SYSTEM_FONT_DIRS` honored) with common family
/// names as fallback; named faces match case-insensitively.
pub(crate) fn resolve_font_bytes(face: &str, bold: bool, italic: bool) -> Option<Vec<u8>> {
    if !matches!(face, "_sans" | "_serif" | "_typewriter") {
        return ash_media::font::find_system_font(face, bold, italic).map(|hit| hit.bytes);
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
        .find_map(|c| ash_media::font::find_system_font_in(&dirs, c, bold, italic).map(|h| h.bytes))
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

pub(crate) fn run_flag(run: &ash_xfl::TextRun, name: &str) -> bool {
    run.raw_attrs.get(name).is_some_and(|v| v == "true")
}

/// Validated dynamic-text paragraph alignment (XSD enum;
/// absent = left; unknown values gate, as static).
pub(crate) fn dynamic_align(run: &ash_xfl::TextRun) -> Option<&'static str> {
    match run.alignment.as_deref() {
        None | Some("left") => Some("left"),
        Some("center") => Some("center"),
        Some("right") => Some("right"),
        Some("justify") => Some("justify"),
        _ => None,
    }
}

/// Points formatting for HTML attrs (integers bare).
pub(crate) fn fmt_points(value: f64) -> String {
    match value.fract() {
        0.0 => format!("{}", value as i32),
        _ => format!("{value}"),
    }
}

/// `<textformat>` attributes for a run's nonzero
/// indent/leftMargin/rightMargin raw attrs (points;
/// TLF TextFieldHtmlExporter form, LTR mapping:
/// leftmargin/rightmargin/indent). Empty when all
/// zero/absent; malformed or non-finite gates.
pub(crate) fn textformat_attrs(run: &ash_xfl::TextRun) -> Option<Vec<(String, String)>> {
    let margin = |name: &str| -> Option<f64> {
        match run.raw_attrs.get(name) {
            None => Some(0.0),
            Some(raw) => raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        }
    };
    let margins = [
        ("leftmargin", margin("leftMargin")?),
        ("rightmargin", margin("rightMargin")?),
        ("indent", margin("indent")?),
    ];
    Some(
        margins
            .into_iter()
            .filter(|(_, value)| *value != 0.0)
            .map(|(name, value)| (name.to_string(), fmt_points(value)))
            .collect(),
    )
}

/// Merge run charsets per (face, style) into embed keys.
fn merged_keys(lines: &[crate::xfl_static_layout::LinePlan<'_>]) -> Vec<StaticFontKey> {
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
    lines: &mut [crate::xfl_static_layout::LinePlan<'_>],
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

/// Layout data for one key (cached clone or fresh build).
fn font_data(
    key: &StaticFontKey,
    fresh: &HashMap<StaticFontKey, ash_media::FontGlyphSet>,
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
                    ash_media::font::advance_tag_units(g, set.units_per_em, false),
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
        // Project-exported outlines by item name and family.
        let project_fonts = self.project_font_map();
        let fresh = match crate::xfl_static_fresh::transcode_fresh(
            &keys,
            &self.static_fonts,
            &project_fonts,
        ) {
            crate::xfl_static_fresh::FreshFonts::Ready(fresh) => fresh,
            crate::xfl_static_fresh::FreshFonts::Gate(face) => {
                self.note_font_gate(format!("unresolved font family '{face}' for static text"));
                return None;
            }
        };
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
        for plan in lines.iter().flat_map(|l| &l.plans) {
            let (ascent, descent) = scaled_metrics(&fonts.get(&plan.key)?.data, plan.height);
            max_ascent = max_ascent.max(ascent);
            max_descent = max_descent.max(descent);
        }
        let box_width = (data.width * 20.0).round() as i32;
        let (mut records, x_min, x_max, y_extent) =
            crate::xfl_static_layout::build_line_records(&lines, &fonts, max_ascent, box_width)?;
        // Element `left` attr = source text-matrix translate-x:
        // shift records/bounds by it (identity matrix emitted).
        let left_twips = data
            .raw_attrs
            .get("left")
            .and_then(|v| v.parse::<f64>().ok())
            .map_or(0, |v| (v * 20.0).round() as i32);
        shift_record_offsets(&mut records, left_twips)?;
        let x_min = x_min.checked_add(left_twips)?;
        let x_max = x_max.checked_add(left_twips)?;
        for key in &keys {
            if let Some(set) = fresh.get(key) {
                let entry = fonts.get(key)?.clone();
                let name = lines
                    .iter()
                    .flat_map(|l| &l.plans)
                    .find(|p| p.key == *key)
                    .map(|p| p.face)?;
                let mut font =
                    ash_media::font::to_swf_font(set, swf::SwfStr::from_utf8_str(name), 2);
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
