#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Dynamic text-element lowering for the XFL `Lowerer` (slice D):
//! generic- and named-device-face dynamic text -> empty
//! device-font `DefineFont2`+`DefineEditText` (player
//! substitution by authored name; named bold/italic runs
//! set the tag style flags). Faces matching a document
//! library font embed (`xfl_font_embed`). Static text
//! lowers in `xfl_static_text`; multi-run dynamic text
//! lowers with first-run field format (lesser styles,
//! underline, unknown `*` markers, empty faces, unknown
//! alignments, and malformed indent/margins gate;
//! url/target anchor attrs encode as `<a>`).

use crate::xfl_sprite::Lowerer;
use std::fmt::Write as _;

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Attribute-value escaping for anchor href/target.
fn escape_attr(text: &str) -> String {
    escape_xml(text).replace('"', "&quot;")
}

/// Opening `<a>` tag for a run's url/target raw attrs
/// (FFDec writes these run attrs from `<a href target>`;
/// TLF importer defaults a missing target to `_self`, so
/// an absent target emits no attribute). Empty = no anchor.
fn anchor_open_tag(run: &flex_xfl::TextRun) -> String {
    let url = run.raw_attrs.get("url").filter(|v| !v.is_empty());
    let target = run.raw_attrs.get("target").filter(|v| !v.is_empty());
    if url.is_none() && target.is_none() {
        return String::new();
    }
    let mut tag = String::from("<a");
    for (name, value) in [("href", url), ("target", target)] {
        if let Some(value) = value {
            let _ = write!(tag, " {name}=\"{}\"", escape_attr(value));
        }
    }
    tag.push('>');
    tag
}

/// Effective (bold, italic) for one run under landed
/// rules: generic faces ignore style attrs.
fn effective_style(run: &flex_xfl::TextRun, face: &str) -> (bool, bool) {
    if matches!(face, "_sans" | "_serif" | "_typewriter") {
        return (false, false);
    }
    (
        crate::xfl_static_text::run_flag(run, "bold"),
        crate::xfl_static_text::run_flag(run, "italic"),
    )
}

/// Opening `<font>` tag for one run (landed defaults:
/// letterSpacing 0, kerning 1; size from `size` else
/// `bitmapSize`/20, color default `#000000`).
fn font_open_tag(run: &flex_xfl::TextRun, face: &str) -> String {
    let size = run
        .size
        .or_else(|| run.bitmap_size.map(|bitmap| bitmap / 20.0))
        .map_or_else(String::new, crate::xfl_static_text::fmt_points);
    let color = run.fill_color.as_deref().unwrap_or("#000000");
    format!(
        "<font face=\"{face}\" size=\"{size}\" color=\"{color}\" letterSpacing=\"0.000000\" kerning=\"1\">"
    )
}

/// Flash initial-text HTML for a single run, one `<p>` per
/// paragraph (characters split on CR/LF): empty paragraphs are
/// `<p align="…"></p>`, content paragraphs wrap a `<font>` with
/// letterSpacing/kerning defaults. A CR at the start of a run yields
/// an empty centered paragraph before the text paragraph.
fn initial_text<'a>(
    align: &str,
    textformat: &str,
    run: &'a flex_xfl::TextRun,
    face: &str,
) -> &'a str {
    let close = if textformat.is_empty() {
        ""
    } else {
        "</textformat>"
    };
    let normalized = run.characters.replace("\r\n", "\n").replace('\r', "\n");
    let paragraphs: Vec<String> = normalized
        .split('\n')
        .map(|paragraph| {
            if paragraph.is_empty() {
                format!("{textformat}<p align=\"{align}\"></p>{close}")
            } else {
                let escaped = escape_xml(paragraph);
                let anchor = anchor_open_tag(run);
                let close_anchor = if anchor.is_empty() { "" } else { "</a>" };
                format!(
                    "{textformat}<p align=\"{align}\">{}{anchor}{escaped}{close_anchor}</font></p>{close}",
                    font_open_tag(run, face)
                )
            }
        })
        .collect();
    Box::leak(paragraphs.concat().into_boxed_str())
}

/// Paragraph-aware initial HTML for multi-run dynamic
/// text: paragraphs flow across runs (a run's first piece
/// continues the current paragraph; each later piece opens
/// a new one with that run's alignment). A paragraph keeps
/// its opening run's alignment; each segment wears its
/// run's `<font>` plus relative `<b>`/`<i>` wraps.
fn multi_run_html(data: &flex_xfl::TextData, displays: &[&str], wraps: &[(bool, bool)]) -> String {
    let mut paragraphs: Vec<(String, String, Vec<String>)> = Vec::new();
    for ((run, display), &(wrap_bold, wrap_italic)) in data.runs.iter().zip(displays).zip(wraps) {
        let align = crate::xfl_static_text::dynamic_align(run).unwrap_or("left");
        let normalized = run.characters.replace("\r\n", "\n").replace('\r', "\n");
        for (i, piece) in normalized.split('\n').enumerate() {
            if i > 0 || paragraphs.is_empty() {
                let textformat =
                    crate::xfl_static_text::textformat_open_tag(run).unwrap_or_default();
                paragraphs.push((align.to_string(), textformat, Vec::new()));
            }
            if piece.is_empty() {
                continue;
            }
            let mut segment = font_open_tag(run, display);
            let anchor = anchor_open_tag(run);
            segment.push_str(&anchor);
            if wrap_bold {
                segment.push_str("<b>");
            }
            if wrap_italic {
                segment.push_str("<i>");
            }
            segment.push_str(&escape_xml(piece));
            if wrap_italic {
                segment.push_str("</i>");
            }
            if wrap_bold {
                segment.push_str("</b>");
            }
            if !anchor.is_empty() {
                segment.push_str("</a>");
            }
            segment.push_str("</font>");
            if let Some((_, _, segments)) = paragraphs.last_mut() {
                segments.push(segment);
            }
        }
    }
    let mut html = String::new();
    for (align, textformat, segments) in &paragraphs {
        html.push_str(textformat);
        html.push_str("<p align=\"");
        html.push_str(align);
        html.push_str("\">");
        for segment in segments {
            html.push_str(segment);
        }
        html.push_str("</p>");
        if !textformat.is_empty() {
            html.push_str("</textformat>");
        }
    }
    html
}

impl<'a> Lowerer<'a> {
    /// Empty device-font character for a generic or named
    /// face: Flash publishes these with no glyphs (player
    /// substitution by name + style flags), deduped by
    /// (face, bold, italic).
    fn font_char(&mut self, face: &'a str, bold: bool, italic: bool) -> Option<u16> {
        let key = (face.to_string(), bold, italic);
        if let Some(id) = self.font_ids.get(&key) {
            return Some(*id);
        }
        let id = self.alloc()?;
        self.font_ids.insert(key, id);
        let mut flags = swf::FontFlag::HAS_WIDE_CODES;
        if bold {
            flags |= swf::FontFlag::IS_BOLD;
        }
        if italic {
            flags |= swf::FontFlag::IS_ITALIC;
        }
        self.defs.push(swf::Tag::DefineFont2(Box::new(swf::Font {
            version: 3,
            id,
            name: swf::SwfStr::from_utf8_str(face),
            language: swf::Language::Latin,
            layout: None,
            glyphs: Vec::new(),
            flags,
        })));
        Some(id)
    }

    /// Lower a text element: static text -> `DefineText2` with
    /// embedded glyphs (`static_text_char`); dynamic text ->
    /// `DefineEditText` (single run, or multi-run with the
    /// first run supplying field format/font — see
    /// `multi_run_text_char`; generic/named device face,
    /// library face embedded — see `xfl_font_embed`).
    pub(crate) fn text_char(&mut self, element: &'a flex_xfl::TimelineElement) -> Option<u16> {
        let data = element.text.as_ref()?;
        if !data.dynamic {
            return self.static_text_char(data);
        }
        if data.runs.len() > 1 {
            return self.multi_run_text_char(data);
        }
        if data.runs.is_empty() {
            return None;
        }
        let run = &data.runs[0];
        let align = crate::xfl_static_text::dynamic_align(run)?;
        let textformat = crate::xfl_static_text::textformat_open_tag(run)?;
        let (font_id, display_face) = self.resolve_field_font(run)?;
        let initial = initial_text(align, &textformat, run, display_face);
        self.emit_edit_text(data, run, font_id, initial)
    }

    /// Field font for one run: library faces (exact name,
    /// or FFDec `*` marker by stripped name) embed; unknown
    /// `*` markers and empty faces gate; device faces
    /// publish empty fonts keyed by name+style, generics
    /// keep their landed style-ignoring shape. Returns the
    /// font id and the display face for initial HTML.
    fn resolve_field_font(&mut self, run: &'a flex_xfl::TextRun) -> Option<(u16, &'a str)> {
        let face = run.face.as_deref()?;
        if face.is_empty() {
            return None;
        }
        let bold = crate::xfl_static_text::run_flag(run, "bold");
        let italic = crate::xfl_static_text::run_flag(run, "italic");
        let generic = matches!(face, "_sans" | "_serif" | "_typewriter");
        let stripped = face.strip_suffix('*').unwrap_or(face);
        let library_item = self.library_fonts.get(stripped).copied();
        if let Some(item) = library_item {
            return Some((
                self.library_font_char(item, stripped, bold, italic)?,
                stripped,
            ));
        }
        if face.ends_with('*') {
            return None;
        }
        let (style_bold, style_italic) = if generic {
            (false, false)
        } else {
            (bold, italic)
        };
        Some((self.font_char(face, style_bold, style_italic)?, face))
    }

    /// Multi-run dynamic text: field format and font come
    /// from the first run (FFDec export seeds run attrs
    /// from the bound font/layout — the publish inverse);
    /// initial HTML composes via `multi_run_html`.
    /// Effective styles (generics ignore style, as landed)
    /// must be supersets of the first run's: added bold/
    /// italic ride `<b>`/`<i>` segments (TLF exporter
    /// nesting FONT>B>I), but HTML has no un-bold/un-italic
    /// form, so lesser styles gate. Library runs emit
    /// their embedded chars per (item, effective style) —
    /// the player resolves HTML faces by name against
    /// embedded chars and device substitution. Anchored
    /// runs encode `<a href target>` inside the segment
    /// `<font>` (TLF exporter nesting); underline raw
    /// attrs gate (no authored form evidenced). All gates
    /// fire before any allocation.
    fn multi_run_text_char(&mut self, data: &'a flex_xfl::TextData) -> Option<u16> {
        let first = &data.runs[0];
        let (bold0, italic0) = effective_style(first, first.face.as_deref()?);
        // Validate every run before any allocation; collect
        // display faces and style wraps for composition.
        let mut displays: Vec<&'a str> = Vec::with_capacity(data.runs.len());
        let mut wraps: Vec<(bool, bool)> = Vec::with_capacity(data.runs.len());
        for run in &data.runs {
            let face = run.face.as_deref()?;
            let (bold, italic) = effective_style(run, face);
            if face.is_empty()
                || (bold0 && !bold)
                || (italic0 && !italic)
                || crate::xfl_static_text::dynamic_align(run).is_none()
                || crate::xfl_static_text::textformat_open_tag(run).is_none()
                || ["underline"]
                    .iter()
                    .any(|k| run.raw_attrs.get(*k).is_some_and(|v| !v.is_empty()))
            {
                return None;
            }
            let stripped = face.strip_suffix('*').unwrap_or(face);
            let is_library = self.library_fonts.contains_key(stripped);
            if face.ends_with('*') && !is_library {
                return None;
            }
            wraps.push((bold && !bold0, italic && !italic0));
            displays.push(if is_library { stripped } else { face });
        }
        let html = multi_run_html(data, &displays, &wraps);
        let (font_id, _) = self.resolve_field_font(first)?;
        // Emit embedded chars for library runs beyond the
        // field run (deduped by item+style) so HTML faces
        // resolve against glyphs present in the SWF.
        for run in &data.runs[1..] {
            let face = run.face.as_deref()?;
            let stripped = face.strip_suffix('*').unwrap_or(face);
            if let Some(item) = self.library_fonts.get(stripped).copied() {
                let (bold, italic) = effective_style(run, face);
                self.library_font_char(item, stripped, bold, italic)?;
            }
        }
        let html: &'a str = Box::leak(html.into_boxed_str());
        self.emit_edit_text(data, first, font_id, html)
    }

    /// Emit the `DefineEditText` tail shared by the
    /// single- and multi-run routes: field format from
    /// `run` (run 0 for multi-run), initial HTML given.
    fn emit_edit_text(
        &mut self,
        data: &'a flex_xfl::TextData,
        run: &'a flex_xfl::TextRun,
        font_id: u16,
        initial: &'a str,
    ) -> Option<u16> {
        let id = self.alloc()?;
        let height = match (run.size, run.bitmap_size) {
            (Some(size), _) => swf::Twips::new((size * 20.0).round() as i32),
            (None, Some(bitmap)) => swf::Twips::new(bitmap.round() as i32),
            (None, None) => swf::Twips::new(240),
        };
        let color = run
            .fill_color
            .as_deref()
            .and_then(crate::xfl::parse_color)
            .map_or(swf::Color::BLACK, |(r, g, b)| swf::Color {
                r,
                g,
                b,
                a: 255,
            });
        let align = run.alignment.as_deref().unwrap_or("left");
        let layout = swf::TextLayout {
            align: match align {
                "center" => swf::TextAlign::Center,
                "right" => swf::TextAlign::Right,
                "justify" => swf::TextAlign::Justify,
                _ => swf::TextAlign::Left,
            },
            left_margin: swf::Twips::ZERO,
            right_margin: swf::Twips::ZERO,
            indent: swf::Twips::ZERO,
            leading: swf::Twips::new(run.line_spacing.map_or(40, |v| (v * 20.0).round() as i32)),
        };
        let bounds = swf::Rectangle {
            x_min: swf::Twips::new(-40),
            y_min: swf::Twips::new(-40),
            x_max: swf::Twips::new((data.width * 20.0).round() as i32 + 40),
            y_max: swf::Twips::new((data.height * 20.0).round() as i32 + 40),
        };
        let not_selectable = data
            .raw_attrs
            .get("isSelectable")
            .is_some_and(|v| v == "false");
        let multiline = data
            .raw_attrs
            .get("lineType")
            .is_some_and(|v| v == "multiline");
        let edit = swf::EditText::new()
            .with_id(id)
            .with_bounds(bounds)
            .with_font_id(font_id, height)
            .with_color(Some(color))
            .with_layout(Some(layout))
            .with_variable_name(swf::SwfStr::from_utf8_str(""))
            .with_initial_text(Some(swf::SwfStr::from_utf8_str(initial)))
            .with_max_length(None)
            .with_is_read_only(true)
            .with_is_selectable(!not_selectable)
            .with_is_multiline(multiline)
            .with_is_word_wrap(multiline)
            .with_is_html(true);
        self.defs.push(swf::Tag::DefineEditText(Box::new(edit)));
        Some(id)
    }
}
