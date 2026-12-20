//! Initial-text HTML serializers for dynamic text
//! (single-run `initial_text`, multi-run
//! `multi_run_html`): per-run <font> segments with
//! absolute <b>/<i>/<u> wraps and <a> anchors, per the
//! TLF HTML exporter (`exportSpanFormat` nesting
//! FONT > A > B > I > U). Player span resolution makes
//! wraps absolute: HTML fields default non-bold/
//! non-italic/non-underlined and tags scope to their
//! contents, so lesser styles encode by omission.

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
pub(crate) fn effective_style(run: &flex_xfl::TextRun, face: &str) -> (bool, bool) {
    if matches!(face, "_sans" | "_serif" | "_typewriter") {
        return (false, false);
    }
    (
        crate::xfl_static_text::run_flag(run, "bold"),
        crate::xfl_static_text::run_flag(run, "italic"),
    )
}

/// Underline open/close tags for a run (single-run
/// serializer; multi-run carries the flag in wraps).
fn underline_tags(run: &flex_xfl::TextRun) -> (&'static str, &'static str) {
    if crate::xfl_static_text::run_flag(run, "underline") {
        ("<u>", "</u>")
    } else {
        ("", "")
    }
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
pub(crate) fn initial_text<'a>(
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
                let (u_open, u_close) = underline_tags(run);
                format!(
                    "{textformat}<p align=\"{align}\">{}{anchor}{u_open}{escaped}{u_close}{close_anchor}</font></p>{close}",
                    font_open_tag(run, face)
                )
            }
        })
        .collect();
    Box::leak(paragraphs.concat().into_boxed_str())
}

/// One run segment: <font> (+ <a>) with absolute
/// <b>/<i>/<u> wraps (TLF exporter nesting order).
fn segment_for(
    run: &flex_xfl::TextRun,
    display: &str,
    piece: &str,
    (wrap_bold, wrap_italic, wrap_underline): (bool, bool, bool),
) -> String {
    let mut segment = font_open_tag(run, display);
    let anchor = anchor_open_tag(run);
    segment.push_str(&anchor);
    for (on, tag) in [
        (wrap_bold, "<b>"),
        (wrap_italic, "<i>"),
        (wrap_underline, "<u>"),
    ] {
        if on {
            segment.push_str(tag);
        }
    }
    segment.push_str(&escape_xml(piece));
    for (on, tag) in [
        (wrap_underline, "</u>"),
        (wrap_italic, "</i>"),
        (wrap_bold, "</b>"),
    ] {
        if on {
            segment.push_str(tag);
        }
    }
    if !anchor.is_empty() {
        segment.push_str("</a>");
    }
    segment.push_str("</font>");
    segment
}

/// Paragraph-aware initial HTML for multi-run dynamic
/// text: paragraphs flow across runs (a run's first piece
/// continues the current paragraph; each later piece opens
/// a new one with that run's alignment). A paragraph keeps
/// its opening run's alignment; each segment wears its
/// run's `<font>` plus absolute `<b>`/`<i>`/`<u>` wraps.
pub(crate) fn multi_run_html(
    data: &flex_xfl::TextData,
    displays: &[&str],
    wraps: &[(bool, bool, bool)],
) -> String {
    let mut paragraphs: Vec<(String, String, Vec<String>)> = Vec::new();
    for ((run, display), &(wrap_bold, wrap_italic, wrap_underline)) in
        data.runs.iter().zip(displays).zip(wraps)
    {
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
            let segment = segment_for(
                run,
                display,
                piece,
                (wrap_bold, wrap_italic, wrap_underline),
            );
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
