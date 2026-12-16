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
//! lowers in `xfl_static_text`; multi-run rich dynamic
//! text, unknown `*` markers, and empty faces gate.

use crate::xfl_sprite::Lowerer;

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Flash initial-text HTML for a single run, one `<p>` per
/// paragraph (characters split on CR/LF): empty paragraphs are
/// `<p align="…"></p>`, content paragraphs wrap a `<font>` with
/// letterSpacing/kerning defaults. A CR at the start of a run yields
/// an empty centered paragraph before the text paragraph.
fn initial_text<'a>(align: &str, run: &'a flex_xfl::TextRun, face: &str) -> &'a str {
    let size = run
        .size
        .or_else(|| run.bitmap_size.map(|bitmap| bitmap / 20.0))
        .map_or_else(String::new, |s| {
            if s.fract() == 0.0 {
                format!("{}", s as i32)
            } else {
                format!("{s}")
            }
        });
    let color = run.fill_color.as_deref().unwrap_or("#000000");
    let normalized = run.characters.replace("\r\n", "\n").replace('\r', "\n");
    let paragraphs: Vec<String> = normalized
        .split('\n')
        .map(|paragraph| {
            if paragraph.is_empty() {
                format!("<p align=\"{align}\"></p>")
            } else {
                let escaped = escape_xml(paragraph);
                format!(
                    "<p align=\"{align}\"><font face=\"{face}\" size=\"{size}\" color=\"{color}\" letterSpacing=\"0.000000\" kerning=\"1\">{escaped}</font></p>"
                )
            }
        })
        .collect();
    Box::leak(paragraphs.concat().into_boxed_str())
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
    /// `DefineEditText` (single run; generic/named device
    /// face, library face embedded — see `xfl_font_embed`;
    /// multi-run rich text gates — the field-format source
    /// run is unevidenced).
    pub(crate) fn text_char(&mut self, element: &'a flex_xfl::TimelineElement) -> Option<u16> {
        let data = element.text.as_ref()?;
        if !data.dynamic {
            return self.static_text_char(data);
        }
        if data.runs.len() != 1 {
            return None;
        }
        let run = &data.runs[0];
        let face = run.face.as_deref()?;
        if face.is_empty() {
            return None;
        }
        let bold = crate::xfl_static_text::run_flag(run, "bold");
        let italic = crate::xfl_static_text::run_flag(run, "italic");
        let generic = matches!(face, "_sans" | "_serif" | "_typewriter");
        // Library-font faces (exact name, or FFDec `*` import
        // marker resolved by stripped name) embed; a `*`
        // marker with no matching item gates. Device faces
        // publish empty fonts keyed by name+style; generics
        // keep their landed style-ignoring shape.
        let stripped = face.strip_suffix('*').unwrap_or(face);
        let library_item = self.library_fonts.get(stripped).copied();
        let (font_id, display_face) = if let Some(item) = library_item {
            (
                self.library_font_char(item, stripped, bold, italic)?,
                stripped,
            )
        } else if face.ends_with('*') {
            return None;
        } else {
            let (style_bold, style_italic) = if generic {
                (false, false)
            } else {
                (bold, italic)
            };
            (self.font_char(face, style_bold, style_italic)?, face)
        };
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
        let initial = initial_text(align, run, display_face);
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
