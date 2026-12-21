//! Initial-text HTML serializers for dynamic text
//! (single-run `initial_text`, multi-run
//! `multi_run_html`): per-run <font> segments with
//! absolute <b>/<i>/<u> wraps and <a> anchors, per the
//! TLF HTML exporter (`exportSpanFormat` nesting
//! FONT > A > B > I > U). Player span resolution makes
//! wraps absolute: HTML fields default non-bold/
//! non-italic/non-underlined and tags scope to their
//! contents, so lesser styles encode by omission.
//!
//! The fragment is the Flash HTML subset (well-formed:
//! every tag closed, attribute values quoted), built as
//! an XML tree and rendered through the shared printer.
//! Compared with the former hand-built strings, values
//! that were interpolated raw (face, color, align) are
//! now attribute-escaped by the printer; parsed values
//! are unchanged.

use ash_ast::xml::XmlNode;
use ash_print::xml::{XmlPrintOptions, element, print_nodes, text};

/// One paragraph under construction: alignment,
/// textformat attributes, segment nodes.
type Paragraph = (String, Vec<(String, String)>, Vec<XmlNode<String>>);

fn options() -> XmlPrintOptions {
    XmlPrintOptions::standalone()
}

fn render(nodes: &[XmlNode<String>]) -> String {
    print_nodes(nodes, &|_: &String| ash_doc_ir::Doc::empty(), &options()).render(
        &ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        },
    )
}

fn attr_refs(attrs: &[(String, String)]) -> Vec<(&str, &str)> {
    attrs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// Anchor attributes for a run's url/target raw attrs
/// (FFDec writes these run attrs from `<a href target>`;
/// TLF importer defaults a missing target to `_self`, so
/// an absent target emits no attribute). Empty = no anchor.
fn anchor_attrs(run: &ash_xfl::TextRun) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    for (name, key) in [("href", "url"), ("target", "target")] {
        if let Some(value) = run.raw_attrs.get(key).filter(|v| !v.is_empty()) {
            attrs.push((name.to_string(), value.clone()));
        }
    }
    attrs
}

/// `<font>` attributes for one run (landed defaults:
/// letterSpacing 0, kerning 1; size from `size` else
/// `bitmapSize`/20, color default `#000000`).
fn font_attrs(run: &ash_xfl::TextRun, face: &str) -> Vec<(String, String)> {
    let size = run
        .size
        .or_else(|| run.bitmap_size.map(|bitmap| bitmap / 20.0))
        .map_or_else(String::new, crate::xfl_static_text::fmt_points);
    let color = run.fill_color.as_deref().unwrap_or("#000000");
    vec![
        ("face".to_string(), face.to_string()),
        ("size".to_string(), size),
        ("color".to_string(), color.to_string()),
        ("letterSpacing".to_string(), "0.000000".to_string()),
        ("kerning".to_string(), "1".to_string()),
    ]
}

/// Effective (bold, italic) for one run under landed
/// rules: generic faces ignore style attrs.
pub(crate) fn effective_style(run: &ash_xfl::TextRun, face: &str) -> (bool, bool) {
    if matches!(face, "_sans" | "_serif" | "_typewriter") {
        return (false, false);
    }
    (
        crate::xfl_static_text::run_flag(run, "bold"),
        crate::xfl_static_text::run_flag(run, "italic"),
    )
}

/// Wrap `node` in a `<textformat>` element when the run
/// carries nonzero margin attributes.
fn wrap_textformat(
    node: XmlNode<String>,
    textformat_attrs: &[(String, String)],
    options: &XmlPrintOptions,
) -> XmlNode<String> {
    if textformat_attrs.is_empty() {
        node
    } else {
        element(
            "textformat",
            &attr_refs(textformat_attrs),
            vec![node],
            options,
        )
    }
}

/// One `<p>` node for a paragraph: empty paragraphs are
/// `<p align="…"></p>`; content paragraphs wrap a
/// `<font>` with letterSpacing/kerning defaults.
fn paragraph_node(
    align: &str,
    segments: Vec<XmlNode<String>>,
    options: &XmlPrintOptions,
) -> XmlNode<String> {
    element("p", &[("align", align)], segments, options)
}

/// Flash initial-text HTML for a single run, one `<p>` per
/// paragraph (characters split on CR/LF): empty paragraphs are
/// `<p align="…"></p>`, content paragraphs wrap a `<font>` with
/// letterSpacing/kerning defaults. A CR at the start of a run yields
/// an empty centered paragraph before the text paragraph.
pub(crate) fn initial_text<'a>(
    align: &str,
    textformat_attrs: &[(String, String)],
    run: &'a ash_xfl::TextRun,
    face: &str,
) -> &'a str {
    let options = options();
    let normalized = run.characters.replace("\r\n", "\n").replace('\r', "\n");
    let anchor = anchor_attrs(run);
    let underline = crate::xfl_static_text::run_flag(run, "underline");
    let paragraphs: Vec<XmlNode<String>> = normalized
        .split('\n')
        .map(|paragraph| {
            let node = if paragraph.is_empty() {
                paragraph_node(align, Vec::new(), &options)
            } else {
                let mut inner = text(paragraph);
                if underline {
                    inner = element("u", &[], vec![inner], &options);
                }
                if !anchor.is_empty() {
                    inner = element("a", &attr_refs(&anchor), vec![inner], &options);
                }
                let font = element(
                    "font",
                    &attr_refs(&font_attrs(run, face)),
                    vec![inner],
                    &options,
                );
                paragraph_node(align, vec![font], &options)
            };
            wrap_textformat(node, textformat_attrs, &options)
        })
        .collect();
    Box::leak(render(&paragraphs).into_boxed_str())
}

/// One run segment: <font> (+ <a>) with absolute
/// <b>/<i>/<u> wraps (TLF exporter nesting order).
fn segment_node(
    run: &ash_xfl::TextRun,
    display: &str,
    piece: &str,
    (wrap_bold, wrap_italic, wrap_underline): (bool, bool, bool),
    options: &XmlPrintOptions,
) -> XmlNode<String> {
    let mut inner = text(piece);
    if wrap_underline {
        inner = element("u", &[], vec![inner], options);
    }
    if wrap_italic {
        inner = element("i", &[], vec![inner], options);
    }
    if wrap_bold {
        inner = element("b", &[], vec![inner], options);
    }
    let anchor = anchor_attrs(run);
    if !anchor.is_empty() {
        inner = element("a", &attr_refs(&anchor), vec![inner], options);
    }
    element(
        "font",
        &attr_refs(&font_attrs(run, display)),
        vec![inner],
        options,
    )
}

/// Paragraph-aware initial HTML for multi-run dynamic
/// text: paragraphs flow across runs (a run's first piece
/// continues the current paragraph; each later piece opens
/// a new one with that run's alignment). A paragraph keeps
/// its opening run's alignment; each segment wears its
/// run's `<font>` plus absolute `<b>`/`<i>`/`<u>` wraps.
pub(crate) fn multi_run_html(
    data: &ash_xfl::TextData,
    displays: &[&str],
    wraps: &[(bool, bool, bool)],
) -> String {
    let options = options();
    let mut paragraphs: Vec<Paragraph> = Vec::new();
    for ((run, display), &(wrap_bold, wrap_italic, wrap_underline)) in
        data.runs.iter().zip(displays).zip(wraps)
    {
        let align = crate::xfl_static_text::dynamic_align(run).unwrap_or("left");
        let normalized = run.characters.replace("\r\n", "\n").replace('\r', "\n");
        for (i, piece) in normalized.split('\n').enumerate() {
            if i > 0 || paragraphs.is_empty() {
                let textformat_attrs =
                    crate::xfl_static_text::textformat_attrs(run).unwrap_or_default();
                paragraphs.push((align.to_string(), textformat_attrs, Vec::new()));
            }
            if piece.is_empty() {
                continue;
            }
            let segment = segment_node(
                run,
                display,
                piece,
                (wrap_bold, wrap_italic, wrap_underline),
                &options,
            );
            if let Some((_, _, segments)) = paragraphs.last_mut() {
                segments.push(segment);
            }
        }
    }
    let roots: Vec<XmlNode<String>> = paragraphs
        .iter()
        .map(|(align, textformat_attrs, segments)| {
            let node = paragraph_node(align, segments.clone(), &options);
            wrap_textformat(node, textformat_attrs, &options)
        })
        .collect();
    render(&roots)
}
