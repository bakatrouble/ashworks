// SPDX-License-Identifier: LGPL-3.0-or-later
//! HTML initial-text runs for edit text (Java
//! `convertHTMLText` + `HTMLTextParser`,
//! `XFLConverter.java:6935-6958` and `:6994-7363`):
//! the `<p>`/`<font>`/`<a>` markup of a
//! `DefineEditText` initial text becomes plain-text
//! runs whose attrs come from the markup over the
//! field's own font/layout defaults.

use super::text_html_emit::put_text;
use super::text_html_entities::{attr, decode_entities, tag_attrs};
use ash_xfl::TextRun;

use ffdec_swf::tags::define_edit_text_tag::DefineEditTextTag;
use ffdec_swf::tags::resolved_tag::ResolvedTag;

use super::context::Converter;

use super::text_layout::font_info;

/// Live parser state (Java `HTMLTextParser` fields).
#[derive(Clone)]
pub(super) struct State {
    pub(super) alignment: Option<String>,
    pub(super) auto_kern: bool,
    pub(super) letter_spacing: f64,
    pub(super) size: i32,
    pub(super) face: Option<String>,
    pub(super) color: Option<String>,
    pub(super) color_alpha: i32,
    pub(super) url: Option<String>,
    pub(super) target: Option<String>,
}

/// Immutable layout margins from the bound field
/// (Java parser `indent`/`leftMargin`/`rightMargin`/
/// `lineSpacing`, seeded from `det` layout and never
/// mutated by markup).
#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) indent: i32,
    pub(super) left_margin: i32,
    pub(super) right_margin: i32,
    pub(super) leading: i32,
}

#[derive(Clone)]
struct HtmlTag {
    name: String,
    attrs: Vec<(String, String)>,
    self_closing: bool,
}

/// Snapshot pushed on `<font>` start (Java stacks).
#[derive(Clone)]
struct FontSnapshot {
    color: Option<String>,
    color_alpha: i32,
    face: Option<String>,
    size: i32,
    letter_spacing: f64,
    auto_kern: bool,
}

fn align_name(align: i32) -> String {
    match align {
        0 => "left",
        1 => "right",
        2 => "center",
        3 => "justify",
        _ => "unknown",
    }
    .to_string()
}

/// Display face for a `<font face>` value: the font
/// whose in-tag name matches, resolved through the
/// DefineFontName/intag chain (Java `:7196-7225`,
/// installed-PS renaming skipped as elsewhere).
/// `None` leaves the current face unchanged.
fn face_for_attr(converter: &mut Converter<'_>, face: &str) -> Option<String> {
    for tag in &converter.swf.tags {
        let (id, intag) = match tag {
            ResolvedTag::DefineFont2(t) => (t.font_id, t.font_name.as_str()),
            ResolvedTag::DefineFont3(t) => (t.font_id, t.font_name.as_str()),
            ResolvedTag::DefineFont4(t) => (t.font_id, t.font_name.as_str()),
            _ => continue,
        };
        if intag == face {
            let info = font_info(converter, id);
            if converter.import_urls.contains_key(&id) {
                let imported = converter.symbol_name_full(id, "Font", false);
                return Some(format!("{imported}*"));
            }
            return Some(info.name);
        }
    }
    None
}

/// Apply one `<font>` start tag to the state (Java
/// `startElement` `font` case, `:7163-7239`).
fn font_start(converter: &mut Converter<'_>, state: &mut State, attrs: &[(String, String)]) {
    if let Some(k) = attr(attrs, "kerning") {
        state.auto_kern = k == "1";
    }
    if let Some(ls) = attr(attrs, "letterSpacing")
        && let Ok(v) = ls.parse::<f64>()
    {
        state.letter_spacing = v;
    }
    if let Some(s) = attr(attrs, "size") {
        if let Some(rest) = s.strip_prefix('+') {
            if let Ok(v) = rest.parse::<i32>() {
                state.size += v;
            }
        } else if let Some(rest) = s.strip_prefix('-') {
            if let Ok(v) = rest.parse::<i32>() {
                state.size -= v;
            }
        } else if let Ok(v) = s.parse::<i32>() {
            state.size = v;
        }
    }
    if let Some(c) = attr(attrs, "color")
        && c.len() == 9
        && c.starts_with('#')
        && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        state.color = Some(format!("#{}", &c[3..]));
    } else if let Some(c) = attr(attrs, "color")
        && c.len() == 7
        && c.starts_with('#')
        && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        state.color = Some(c.to_string());
        state.color_alpha = 255;
    }
    if let Some(f) = attr(attrs, "face")
        && let Some(face) = face_for_attr(converter, f)
    {
        state.face = Some(face);
    }
}

/// Restore state on `</font>` (Java `endElement`
/// `font` case, `:7263-7294`).
fn font_end(state: &mut State, stack: &mut Vec<FontSnapshot>) {
    stack.pop();
    state.color = None;
    state.color_alpha = 255;
    state.face = None;
    state.auto_kern = false;
    state.letter_spacing = 0.0;
    state.size = 10;
    if let Some(top) = stack.last() {
        state.color.clone_from(&top.color);
        state.color_alpha = top.color_alpha;
        state.face.clone_from(&top.face);
        state.size = top.size;
        state.letter_spacing = top.letter_spacing;
        state.auto_kern = top.auto_kern;
    }
}

/// HTML runs of an edit text's initial text (Java
/// `convertHTMLText`, `:6935-6958`): one run per
/// text chunk, paragraph breaks as `"\r\n"` runs,
/// and a single empty run when the markup carries
/// no text (`endDocument`, `:7356-7361`).
pub fn html_text_runs(
    converter: &mut Converter<'_>,
    det: &DefineEditTextTag,
    font_id: Option<i32>,
    initial_face: Option<String>,
    html: &str,
) -> Vec<TextRun> {
    let (state, layout) = initial_parser_state(det, font_id, initial_face);
    scan_html(converter, state, &layout, html)
}

fn initial_parser_state(
    det: &DefineEditTextTag,
    font_id: Option<i32>,
    initial_face: Option<String>,
) -> (State, Layout) {
    let (indent, left_margin, right_margin, leading, alignment) = if det.has_layout {
        (
            det.indent,
            det.left_margin,
            det.right_margin,
            det.leading,
            align_name(det.align),
        )
    } else {
        (-1, -1, -1, -1, "left".to_string())
    };
    let (color, color_alpha) = match (det.has_text_color, det.text_color) {
        (true, Some(c)) => (
            Some(format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue)),
            c.alpha,
        ),
        _ => (None, 255),
    };
    let size = if font_id.is_some() && det.font_height > -1 {
        det.font_height / 20
    } else {
        -1
    };
    (
        State {
            alignment: det.has_layout.then_some(alignment),
            auto_kern: false,
            letter_spacing: 0.0,
            size,
            face: initial_face,
            color,
            color_alpha,
            url: None,
            target: None,
        },
        Layout {
            indent,
            left_margin,
            right_margin,
            leading,
        },
    )
}

fn snapshot(state: &State) -> FontSnapshot {
    FontSnapshot {
        color: state.color.clone(),
        color_alpha: state.color_alpha,
        face: state.face.clone(),
        size: state.size,
        letter_spacing: state.letter_spacing,
        auto_kern: state.auto_kern,
    }
}

fn scan_html(
    converter: &mut Converter<'_>,
    mut state: State,
    layout: &Layout,
    html: &str,
) -> Vec<TextRun> {
    let mut stack = vec![snapshot(&state)];
    let mut runs = Vec::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        if lt > 0 {
            put_text(&state, layout, &mut runs, &decode_entities(&rest[..lt]));
        }
        let body_src = &rest[lt + 1..];
        let Some(gt) = body_src.find('>') else {
            put_text(&state, layout, &mut runs, &decode_entities(&rest[lt..]));
            return finish_runs(&state, layout, runs);
        };
        process_tag(
            converter,
            &mut state,
            layout,
            &mut stack,
            &mut runs,
            &body_src[..gt],
        );
        rest = &body_src[gt + 1..];
    }
    if !rest.is_empty() {
        put_text(&state, layout, &mut runs, &decode_entities(rest));
    }
    finish_runs(&state, layout, runs)
}

fn finish_runs(state: &State, layout: &Layout, mut runs: Vec<TextRun>) -> Vec<TextRun> {
    if runs.is_empty() {
        put_text(state, layout, &mut runs, "");
    }
    runs
}

fn process_tag(
    converter: &mut Converter<'_>,
    state: &mut State,
    layout: &Layout,
    stack: &mut Vec<FontSnapshot>,
    runs: &mut Vec<TextRun>,
    body: &str,
) {
    let body = body.trim();
    let closing = body.starts_with('/');
    let body = body.strip_prefix('/').unwrap_or(body).trim();
    let self_closing = body.ends_with('/');
    let body = body.strip_suffix('/').unwrap_or(body).trim();
    let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
    let tag = HtmlTag {
        name: body[..name_end].to_ascii_lowercase(),
        attrs: tag_attrs(&body[name_end..]),
        self_closing,
    };
    if closing {
        close_tag(&tag.name, state, stack);
    } else {
        open_tag(converter, &tag, state, layout, stack, runs);
    }
}

fn close_tag(name: &str, state: &mut State, stack: &mut Vec<FontSnapshot>) {
    match name {
        "font" => font_end(state, stack),
        "a" => {
            state.url = None;
            state.target = None;
        }
        _ => {}
    }
}

fn open_tag(
    converter: &mut Converter<'_>,
    tag: &HtmlTag,
    state: &mut State,
    layout: &Layout,
    stack: &mut Vec<FontSnapshot>,
    runs: &mut Vec<TextRun>,
) {
    match tag.name.as_str() {
        "p" => {
            if let Some(a) = attr(&tag.attrs, "align") {
                state.alignment = Some(a.to_string());
            }
            if !runs.is_empty() {
                put_text(state, layout, runs, "\r\n");
            }
        }
        "font" => {
            font_start(converter, state, &tag.attrs);
            stack.push(snapshot(state));
            if tag.self_closing {
                font_end(state, stack);
            }
        }
        "a" => {
            state.url = attr(&tag.attrs, "href").map(str::to_string);
            state.target = attr(&tag.attrs, "target").map(str::to_string);
        }
        // b/i/u/li only feed the installed-font PS-name choice in Java.
        _ => {}
    }
}
