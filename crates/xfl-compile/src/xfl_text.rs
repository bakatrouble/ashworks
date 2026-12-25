#![expect(
    clippy::cast_possible_truncation,
    reason = "XFL px/twips conversions round before casting; canvas-bounded values"
)]
//! Dynamic text-element lowering for the XFL `Lowerer`:
//! generic- and named-device-face dynamic text -> empty
//! device-font `DefineFont2`+`DefineEditText` (player
//! substitution by authored name; named bold/italic runs
//! set the tag style flags). Faces matching a document
//! library font embed (`xfl_font_embed`). Static text
//! lowers in `xfl_static_text`; multi-run dynamic text
//! lowers with first-run field format (unknown `*`
//! markers, empty faces, unknown alignments, and
//! malformed indent/margins gate; url/target anchor
//! attrs encode as `<a>`, style and underline variance
//! as absolute `<b>`/`<i>`/`<u>` wraps — serializers
//! in `xfl_text_html`).

use crate::xfl_place::{Placement, compose, cxform, swf_matrix};
use crate::xfl_sprite::Lowerer;
use crate::xfl_text_html::{effective_style, initial_text, multi_run_html};
use ash_xfl::Matrix2d;
use std::collections::HashMap;

/// Static text rendered with device fonts (`fontRenderingMode`
/// `device`): Flash publishes it as a read-only unselectable
/// `DefineEditText` over an empty device font, never as
/// outline `DefineText`.
fn is_device_static(data: &ash_xfl::TextData) -> bool {
    !data.dynamic
        && data
            .raw_attrs
            .get("fontRenderingMode")
            .is_some_and(|mode| mode == "device")
}

impl<'a> Lowerer<'a> {
    /// Placement for one text element in a sprite timeline
    /// (extracted from `place_element`): resolved char +
    /// composed matrix/cxform/name/filters/blend/cache; no
    /// clip. Unresolved faces gate the document (`None`).
    #[expect(
        clippy::too_many_arguments,
        reason = "placement helper carries slot accumulators like place_element"
    )]
    pub(crate) fn place_text_element(
        &mut self,
        element: &'a ash_xfl::TimelineElement,
        parent: &Matrix2d,
        depth: u16,
        active: &mut HashMap<u16, Placement<'a>>,
        filters: Option<Vec<swf::Filter>>,
        blend_mode: Option<swf::BlendMode>,
        is_bitmap_cached: Option<bool>,
    ) -> Option<()> {
        let crate::xfl_static_text::TextChar::Char(character) = self.text_char(element)?;
        let own = element.matrix.unwrap_or_default();
        let color_transform = element.color.as_ref().and_then(cxform);
        active.insert(
            depth,
            Placement {
                character,
                matrix: swf_matrix(&compose(parent, &own)),
                color_transform,
                name: element.name.as_deref(),
                filters,
                clip_depth: None,
                blend_mode,
                is_bitmap_cached,
                ratio: None,
            },
        );
        Some(())
    }

    /// Empty device-font character for a generic or named
    /// face: Flash publishes these with no glyphs (player
    /// substitution by name + style flags), deduped by
    /// (face, bold, italic).
    fn font_char(&mut self, face: &'a str, bold: bool, italic: bool) -> Option<u16> {
        let key = (face.to_string(), bold, italic);
        if let Some(id) = self.font_ids.get(&key) {
            return Some(*id);
        }
        // An embedded shared font already carries this
        // face (static/dynamic union); reuse it instead
        // of emitting an empty same-name device font.
        if let Some(shared) = self.shared_fonts.get(&key) {
            let id = shared.id;
            self.font_ids.insert(key, id);
            return Some(id);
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
    /// `None` gates the document; `Some(Drop)` drops the
    /// element (unembeddable library-face static text — see
    /// `static_text_char`); `Some(Char(id))` is the char.
    pub(crate) fn text_char(
        &mut self,
        element: &'a ash_xfl::TimelineElement,
    ) -> Option<crate::xfl_static_text::TextChar> {
        let data = element.text.as_ref()?;
        if !data.dynamic && !is_device_static(data) {
            return self.static_text_char(data);
        }
        if data.runs.len() > 1 {
            return self
                .multi_run_text_char(data)
                .map(crate::xfl_static_text::TextChar::Char);
        }
        if data.runs.is_empty() {
            return None;
        }
        let run = &data.runs[0];
        let align = crate::xfl_static_text::dynamic_align(run)?;
        let textformat = crate::xfl_static_text::textformat_attrs(run)?;
        let (font_id, display_face, embedded) =
            self.resolve_field_font(run, is_device_static(data))?;
        let initial = initial_text(align, &textformat, run, display_face);
        self.emit_edit_text(data, run, font_id, initial, embedded)
            .map(crate::xfl_static_text::TextChar::Char)
    }

    /// Library font item for a run face: exact item name
    /// first, then the item `font` family (FFDec runs
    /// carry the family, items are keyed by name — the
    /// same order `font_bytes_for` uses for static text).
    fn library_font_item(&self, face: &str) -> Option<&'a ash_xfl::FontItem> {
        let stripped = face.strip_suffix('*').unwrap_or(face);
        if let Some(item) = self.library_fonts.get(stripped) {
            return Some(item);
        }
        self.library_fonts.values().copied().find(|item| {
            item.raw_attrs
                .get("font")
                .is_some_and(|f| f.trim() == stripped)
        })
    }

    /// Field font for one run: library faces (exact name,
    /// family, or FFDec `*` marker by stripped name)
    /// embed; unknown `*` markers and empty faces gate;
    /// device faces publish empty fonts keyed by
    /// name+style, generics keep their landed
    /// style-ignoring shape. Returns the font id, the
    /// display face for initial HTML, and whether the
    /// font carries embedded glyphs.
    fn resolve_field_font(
        &mut self,
        run: &'a ash_xfl::TextRun,
        device: bool,
    ) -> Option<(u16, &'a str, bool)> {
        let face = run.face.as_deref()?;
        if face.is_empty() {
            return None;
        }
        let bold = crate::xfl_static_text::run_flag(run, "bold");
        let italic = crate::xfl_static_text::run_flag(run, "italic");
        let generic = matches!(face, "_sans" | "_serif" | "_typewriter");
        let stripped = face.strip_suffix('*').unwrap_or(face);
        // Device-rendered static text never embeds outlines:
        // the face substitutes by name in the player.
        let library_item = if device {
            None
        } else {
            self.library_font_item(face)
        };
        if let Some(item) = library_item {
            return Some((
                self.library_font_char(item, stripped, bold, italic)?,
                stripped,
                true,
            ));
        }
        if face.ends_with('*') && !device {
            return None;
        }
        let face = if device { stripped } else { face };
        let (style_bold, style_italic) = if generic {
            (false, false)
        } else {
            (bold, italic)
        };
        Some((self.font_char(face, style_bold, style_italic)?, face, false))
    }

    /// Multi-run dynamic text: field format and font come
    /// from the first run (FFDec export seeds run attrs
    /// from the bound font/layout — the publish inverse);
    /// initial HTML composes via `multi_run_html`.
    /// Style wraps are absolute (TLF exporter nests
    /// `<b>`/`<i>`/`<u>` per span; player HTML fields
    /// default non-bold/non-italic/non-underlined and
    /// tags scope to their contents), so lesser styles
    /// encode by omission and underline rides `<u>`.
    /// Library runs emit their embedded chars per
    /// (item, effective style) — the player resolves
    /// HTML faces by name+span style against embedded
    /// chars and device substitution. Anchored runs
    /// encode `<a href target>` inside the segment
    /// `<font>` (TLF exporter nesting). All gates fire
    /// before any allocation.
    fn multi_run_text_char(&mut self, data: &'a ash_xfl::TextData) -> Option<u16> {
        let first = &data.runs[0];
        first.face.as_deref()?;
        // Validate every run before any allocation; collect
        // display faces and style wraps for composition.
        let mut displays: Vec<&'a str> = Vec::with_capacity(data.runs.len());
        let mut wraps: Vec<(bool, bool, bool)> = Vec::with_capacity(data.runs.len());
        for run in &data.runs {
            let face = run.face.as_deref()?;
            let (bold, italic) = effective_style(run, face);
            if face.is_empty()
                || crate::xfl_static_text::dynamic_align(run).is_none()
                || crate::xfl_static_text::textformat_attrs(run).is_none()
            {
                return None;
            }
            let stripped = face.strip_suffix('*').unwrap_or(face);
            let is_library = self.library_font_item(face).is_some();
            if face.ends_with('*') && !is_library {
                return None;
            }
            let underline = crate::xfl_static_text::run_flag(run, "underline");
            wraps.push((bold, italic, underline));
            displays.push(if is_library { stripped } else { face });
        }
        let html = multi_run_html(data, &displays, &wraps);
        let device = is_device_static(data);
        let (font_id, _, embedded) = self.resolve_field_font(first, device)?;
        // Emit embedded chars for library runs beyond the
        // field run (deduped by item+style) so HTML faces
        // resolve against glyphs present in the SWF.
        for run in &data.runs[1..] {
            let face = run.face.as_deref()?;
            let stripped = face.strip_suffix('*').unwrap_or(face);
            if let Some(item) = self.library_font_item(face).filter(|_| !device) {
                let (bold, italic) = effective_style(run, face);
                self.library_font_char(item, stripped, bold, italic)?;
            }
        }
        let html: &'a str = Box::leak(html.into_boxed_str());
        self.emit_edit_text(data, first, font_id, html, embedded)
    }

    /// Emit the `DefineEditText` tail shared by the
    /// single- and multi-run routes: field format from
    /// `run` (run 0 for multi-run), initial HTML given.
    fn emit_edit_text(
        &mut self,
        data: &'a ash_xfl::TextData,
        run: &'a ash_xfl::TextRun,
        font_id: u16,
        initial: &'a str,
        embedded: bool,
    ) -> Option<u16> {
        // Field attrs (FFDec classic export vocabulary):
        // malformed maxCharacters gates before allocation.
        let max_length = match data.raw_attrs.get("maxCharacters") {
            None => None,
            Some(raw) => Some(raw.trim().parse::<u16>().ok()?),
        };
        let variable_name = data
            .raw_attrs
            .get("variableName")
            .map_or("", String::as_str);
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
        // Static text fields are unselectable unless authored
        // selectable; dynamic fields default selectable.
        let selectable = data
            .raw_attrs
            .get("isSelectable")
            .map_or(data.dynamic, |v| v != "false");
        let line_type = data.raw_attrs.get("lineType").map(String::as_str);
        let multiline = line_type.is_some_and(|v| v == "multiline");
        // `multiline no wrap` keeps line breaks without wrapping.
        let no_wrap_multiline = line_type.is_some_and(|v| v == "multiline no wrap");
        let edit = swf::EditText::new()
            .with_id(id)
            .with_bounds(bounds)
            .with_font_id(font_id, height)
            .with_color(Some(color))
            .with_layout(Some(layout))
            .with_variable_name(swf::SwfStr::from_utf8_str(variable_name))
            .with_initial_text(Some(swf::SwfStr::from_utf8_str(initial)))
            .with_max_length(max_length)
            .with_is_read_only(!data.input)
            .with_is_selectable(selectable)
            .with_is_multiline(multiline || no_wrap_multiline)
            .with_is_word_wrap(multiline)
            // Embedded library fonts publish with glyph
            // outlines (Flash `useOutlines`); device faces
            // substitute by name in the player.
            .with_use_outlines(embedded)
            .with_is_html(true);
        self.defs.push(swf::Tag::DefineEditText(Box::new(edit)));
        Some(id)
    }
}
