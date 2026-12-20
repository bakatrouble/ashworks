//! `DOMTLFText` -> classic `TextData`, static subset only
//! (Point, readOnly, plain p/span/br): paragraphs become
//! runs with `paragraph_start` stamped, spans resolve
//! through the TLF cascade. Outside the subset: `None`
//! (placement gates loudly on the preserved element).

#![expect(
    clippy::cast_precision_loss,
    reason = "twip bounds are small ints; px conversion only"
)]

use crate::model::{RawAttrs, TextData, TextRun};
use crate::timeline::{attr, child, children_named, local, raw_attrs};
use crate::tlf_format::{
    CHAR_ATTRS, CharFmt, PARA_ATTRS, ParaFmt, bound, object_gates, parse_char_attrs,
    parse_para_attrs, subset_attrs,
};
use roxmltree::Node;
use std::collections::HashSet;

fn span_text(span: Node) -> Option<String> {
    let mut text = String::new();
    for child in span.children() {
        if child.is_text() {
            text.push_str(child.text().unwrap_or(""));
        } else if local(child) == "br" && child.attributes().next().is_none() {
            text.push('\r');
        } else {
            return None;
        }
    }
    Some(text)
}

fn make_run(
    text: String,
    resolved: &CharFmt,
    para: &ParaFmt,
    align: &str,
    fonts: &HashSet<String>,
    first: bool,
) -> Option<TextRun> {
    let face = resolved.face.as_ref()?;
    if !fonts.contains(face) {
        return None;
    }
    let ltr = para.ltr.unwrap_or(true);
    let (start_indent, end_indent) = (
        para.start_indent.unwrap_or(0.0),
        para.end_indent.unwrap_or(0.0),
    );
    let (left_margin, right_margin) = if ltr {
        (start_indent, end_indent)
    } else {
        (end_indent, start_indent)
    };
    let mut raw: RawAttrs = std::collections::BTreeMap::new();
    if resolved.bold.unwrap_or(false) {
        raw.insert("bold".to_string(), "true".to_string());
    }
    if resolved.italic.unwrap_or(false) {
        raw.insert("italic".to_string(), "true".to_string());
    }
    if resolved.underline.unwrap_or(false) {
        raw.insert("underline".to_string(), "true".to_string());
    }
    for (name, value) in [
        ("indent", para.indent.unwrap_or(0.0)),
        ("leftMargin", left_margin),
        ("rightMargin", right_margin),
    ] {
        if value != 0.0 {
            raw.insert(name.to_string(), format!("{value}"));
        }
    }
    Some(TextRun {
        characters: text,
        face: Some(face.clone()),
        size: resolved.size,
        bitmap_size: None,
        fill_color: resolved.color.clone(),
        alignment: Some(align.to_string()),
        line_spacing: None,
        paragraph_start: first,
        raw_attrs: raw,
    })
}

/// One span → run over the given cascade base
/// (paragraph format, or link format inside `<a>`).
fn convert_span(
    child: Node,
    base: &CharFmt,
    para: &ParaFmt,
    align: &str,
    fonts: &HashSet<String>,
    first: bool,
) -> Option<TextRun> {
    if !subset_attrs(child, CHAR_ATTRS) {
        return None;
    }
    let text = span_text(child)?;
    if text.is_empty() || (first && text.starts_with('\r')) {
        return None;
    }
    let mut resolved = CharFmt::default();
    resolved.overlay(base);
    resolved.overlay(&parse_char_attrs(child)?);
    make_run(text, &resolved, para, align, fonts, first)
}

/// TLF `<a>` inline (SDK TextLayoutImporter maps "a"
/// to LinkElement; href/target string properties,
/// format attrs cascade): spans inside convert over
/// the link format layer and carry classic url/target
/// raw attrs (empty values omitted, classic anchor
/// semantics). Non-span children, direct text, nested
/// anchors and unknown attrs gate.
fn convert_link(
    link: Node,
    p_char: &CharFmt,
    para: &ParaFmt,
    align: &str,
    fonts: &HashSet<String>,
    runs: &mut Vec<TextRun>,
) -> Option<()> {
    let mut allowed: Vec<&str> = CHAR_ATTRS.to_vec();
    allowed.extend(["href", "target"]);
    if !subset_attrs(link, &allowed) {
        return None;
    }
    let href = attr(link, "href").filter(|v| !v.is_empty());
    let target = attr(link, "target").filter(|v| !v.is_empty());
    let mut a_char = CharFmt::default();
    a_char.overlay(p_char);
    a_char.overlay(&parse_char_attrs(link)?);
    let mut seen = false;
    for child in link.children() {
        if child.is_text() {
            if !child.text().unwrap_or("").trim().is_empty() {
                return None;
            }
            continue;
        }
        if local(child) != "span" {
            return None;
        }
        let first = runs.is_empty();
        let mut run = convert_span(child, &a_char, para, align, fonts, first)?;
        if let Some(url) = href {
            run.raw_attrs.insert("url".to_string(), url.to_string());
        }
        if let Some(t) = target {
            run.raw_attrs.insert("target".to_string(), t.to_string());
        }
        runs.push(run);
        seen = true;
    }
    seen.then_some(())
}

fn convert_paragraph(
    p: Node,
    flow_char: &CharFmt,
    flow_para: &ParaFmt,
    fonts: &HashSet<String>,
) -> Option<Vec<TextRun>> {
    let mut para = ParaFmt::default();
    para.overlay(flow_para);
    para.overlay(&parse_para_attrs(p)?);
    let ltr = para.ltr.unwrap_or(true);
    let align = match (para.align.as_deref().unwrap_or("start"), ltr) {
        ("start", true) | ("end", false) => "left",
        ("start", false) | ("end", true) => "right",
        ("center", _) => "center",
        ("justify", _) => "justify",
        _ => return None,
    };
    let mut p_char = CharFmt::default();
    p_char.overlay(flow_char);
    p_char.overlay(&parse_char_attrs(p)?);
    let mut runs: Vec<TextRun> = Vec::new();
    let first_run = 0;
    for child in p.children() {
        if child.is_text() {
            if !child.text().unwrap_or("").trim().is_empty() {
                return None;
            }
            continue;
        }
        match local(child) {
            "span" => {
                let first = runs.len() == first_run;
                runs.push(convert_span(child, &p_char, &para, align, fonts, first)?);
            }
            "a" => convert_link(child, &p_char, &para, align, fonts, &mut runs)?,
            "br" => {
                if child.attributes().next().is_some() {
                    return None;
                }
                runs.last_mut()?.characters.push('\r');
            }
            _ => return None,
        }
    }
    if runs.len() == first_run {
        return None;
    }
    Some(runs)
}

/// Field mapping for the converted payload:
/// readSelect converts to a dynamic display field,
/// readWrite to the dynamic input form, over the
/// same cascade runs; multiline carries as classic
/// `lineType`, maxChars as classic `maxCharacters`
/// (classic dynamic equivalents, FFDec export
/// vocabulary); variableName rides the node raw attrs.
/// readOnly (incl. absent = XSD default) stays static.
fn field_attrs(node: Node, object: Node) -> (bool, bool, RawAttrs) {
    let policy = attr(object, "editPolicy");
    let dynamic = matches!(policy, Some("readSelect" | "readWrite"));
    let input = policy == Some("readWrite");
    let mut raw = raw_attrs(node);
    if dynamic && attr(object, "multiline") == Some("true") {
        raw.insert("lineType".to_string(), "multiline".to_string());
    }
    if let Some(max) = attr(object, "maxChars") {
        raw.insert("maxCharacters".to_string(), max.trim().to_string());
    }
    (dynamic, input, raw)
}

pub(crate) fn parse_tlf_text(node: Node) -> Option<TextData> {
    // variableName (DOMTLFText node attr) carries through
    // raw_attrs to the classic field attr (see below).
    let fonts: HashSet<String> = {
        let mut set = HashSet::new();
        if let Some(fonts_node) = child(node, "tlfFonts") {
            for entry in children_named(fonts_node, "TLFFont") {
                set.insert(attr(entry, "platformName")?.to_string());
            }
        }
        set
    };
    let markup = child(node, "markup")?;
    let object = child(markup, "tlfTextObject")?;
    object_gates(object)?;
    if object
        .children()
        .filter(Node::is_element)
        .any(|c| local(c) != "TextFlow")
    {
        return None;
    }
    let flows = children_named(object, "TextFlow");
    let [flow] = flows.as_slice() else {
        return None;
    };
    let mut flow_allowed: Vec<&str> = CHAR_ATTRS.to_vec();
    flow_allowed.extend(PARA_ATTRS);
    flow_allowed.extend(["version", "lineBreak"]);
    if !subset_attrs(*flow, &flow_allowed) {
        return None;
    }
    if flow
        .children()
        .filter(roxmltree::Node::is_text)
        .any(|c| !c.text().unwrap_or("").trim().is_empty())
    {
        return None;
    }
    // Wrapping gate: TLF default lineBreak is toFit
    // (SDK TextLayoutFormat), which wraps at container
    // width — landed layout never wraps. Explicit-only
    // breaks land for both types; absent lineBreak
    // lands only for Point (unbounded container).
    let line_break = attr(*flow, "lineBreak");
    let is_para = attr(object, "type") == Some("Paragraph");
    if !matches!(line_break, None | Some("explicit")) || (is_para && line_break.is_none()) {
        return None;
    }
    let flow_char = parse_char_attrs(*flow)?;
    let flow_para = parse_para_attrs(*flow)?;
    let left = bound(node, "left")?;
    let top = bound(node, "top")?;
    let right = bound(node, "right")?;
    let bottom = bound(node, "bottom")?;
    if right < left || bottom < top {
        return None;
    }
    let mut runs: Vec<TextRun> = Vec::new();
    for p in flow.children().filter(Node::is_element) {
        if local(p) != "p" {
            return None;
        }
        if !subset_attrs(p, &flow_allowed) {
            return None;
        }
        runs.extend(convert_paragraph(p, &flow_char, &flow_para, &fonts)?);
    }
    if runs.is_empty() {
        return None;
    }
    let (dynamic, input, raw) = field_attrs(node, object);
    Some(TextData {
        dynamic,
        input,
        width: (right - left) as f64 / 20.0,
        height: (bottom - top) as f64 / 20.0,
        runs,
        raw_attrs: raw,
    })
}
