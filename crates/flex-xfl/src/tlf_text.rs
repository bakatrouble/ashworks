//! `DOMTLFText` -> classic `TextData`, static subset only
//! (Point, readOnly, plain p/span/br): paragraphs become
//! runs with `paragraph_start` stamped, spans resolve
//! through the TLF cascade. Outside the subset: `None`
//! (placement gates loudly on the preserved element).

#![allow(
    clippy::cast_precision_loss,
    reason = "twip bounds are small ints; px conversion only"
)]

use crate::model::{RawAttrs, TextData, TextRun};
use crate::timeline::{attr, child, children_named, local, raw_attrs};
use roxmltree::Node;
use std::collections::HashSet;

const CHAR_ATTRS: &[&str] = &["fontFamily", "fontSize", "color", "fontWeight", "fontStyle"];
const PARA_ATTRS: &[&str] = &[
    "textAlign",
    "direction",
    "textIndent",
    "paragraphStartIndent",
    "paragraphEndIndent",
    "textAlignLast",
];

#[derive(Clone, Default)]
struct CharFmt {
    face: Option<String>,
    size: Option<f64>,
    color: Option<String>,
    bold: Option<bool>,
    italic: Option<bool>,
}

impl CharFmt {
    fn overlay(&mut self, other: &CharFmt) {
        if other.face.is_some() {
            self.face.clone_from(&other.face);
        }
        if other.size.is_some() {
            self.size = other.size;
        }
        if other.color.is_some() {
            self.color.clone_from(&other.color);
        }
        if other.bold.is_some() {
            self.bold = other.bold;
        }
        if other.italic.is_some() {
            self.italic = other.italic;
        }
    }
}

#[derive(Clone, Default)]
struct ParaFmt {
    align: Option<String>,
    ltr: Option<bool>,
    indent: Option<f64>,
    start_indent: Option<f64>,
    end_indent: Option<f64>,
}

impl ParaFmt {
    fn overlay(&mut self, other: &ParaFmt) {
        if other.align.is_some() {
            self.align.clone_from(&other.align);
        }
        if other.ltr.is_some() {
            self.ltr = other.ltr;
        }
        if other.indent.is_some() {
            self.indent = other.indent;
        }
        if other.start_indent.is_some() {
            self.start_indent = other.start_indent;
        }
        if other.end_indent.is_some() {
            self.end_indent = other.end_indent;
        }
    }
}

fn num(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn subset_attrs(node: Node, allowed: &[&str]) -> bool {
    node.attributes().all(|a| allowed.contains(&a.name()))
}

fn parse_color(value: &str) -> Option<String> {
    let hex = value
        .strip_prefix('#')
        .or_else(|| value.strip_prefix("0x"))
        .or_else(|| value.strip_prefix("0X"))?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{hex}"))
}

fn parse_char_attrs(node: Node) -> Option<CharFmt> {
    let mut fmt = CharFmt::default();
    if let Some(v) = attr(node, "fontFamily") {
        fmt.face = Some(v.to_string());
    }
    if let Some(v) = attr(node, "fontSize") {
        fmt.size = Some(num(v).filter(|s| *s > 0.0)?);
    }
    if let Some(v) = attr(node, "color") {
        fmt.color = Some(parse_color(v)?);
    }
    if let Some(v) = attr(node, "fontWeight") {
        fmt.bold = Some(match v {
            "normal" => false,
            "bold" => true,
            _ => return None,
        });
    }
    if let Some(v) = attr(node, "fontStyle") {
        fmt.italic = Some(match v {
            "normal" => false,
            "italic" => true,
            _ => return None,
        });
    }
    Some(fmt)
}

fn parse_para_attrs(node: Node) -> Option<ParaFmt> {
    let mut fmt = ParaFmt::default();
    if let Some(v) = attr(node, "textAlign") {
        fmt.align = Some(v.to_string());
    }
    if let Some(v) = attr(node, "direction") {
        fmt.ltr = Some(match v {
            "ltr" => true,
            "rtl" => false,
            _ => return None,
        });
    }
    for (name, slot) in [
        ("textIndent", &mut fmt.indent),
        ("paragraphStartIndent", &mut fmt.start_indent),
        ("paragraphEndIndent", &mut fmt.end_indent),
    ] {
        if let Some(v) = attr(node, name) {
            *slot = Some(num(v)?);
        }
    }
    if let Some(v) = attr(node, "textAlignLast")
        && v != "start"
    {
        return None;
    }
    Some(fmt)
}

fn object_gates(obj: Node) -> Option<()> {
    if !matches!(attr(obj, "type"), None | Some("Point"))
        || !matches!(attr(obj, "editPolicy"), None | Some("readOnly"))
    {
        return None;
    }
    if attr(obj, "multiline") == Some("true") || attr(obj, "maxChars").is_some() {
        return None;
    }
    if attr(obj, "columnCount").is_some_and(|v| v.trim() != "1") {
        return None;
    }
    for name in [
        "columnGap",
        "paddingLeft",
        "paddingTop",
        "paddingRight",
        "paddingBottom",
        "redOffset",
        "greenOffset",
        "blueOffset",
    ] {
        if let Some(v) = attr(obj, name)
            && num(v)? != 0.0
        {
            return None;
        }
    }
    if attr(obj, "background") == Some("true")
        || attr(obj, "border") == Some("true")
        || attr(obj, "brightness").is_some()
        || attr(obj, "tintColor").is_some()
        || attr(obj, "tintMultiplier").is_some()
    {
        return None;
    }
    if attr(obj, "verticalAlign").is_some_and(|v| v != "top")
        || attr(obj, "firstBaselineOffset").is_some_and(|v| v != "auto")
    {
        return None;
    }
    Some(())
}

fn bound(node: Node, name: &str) -> Option<i64> {
    attr(node, name).map_or(Some(0), |v| v.trim().parse().ok())
}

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
                if !subset_attrs(child, CHAR_ATTRS) {
                    return None;
                }
                let text = span_text(child)?;
                if text.is_empty() || (runs.len() == first_run && text.starts_with('\r')) {
                    return None;
                }
                let mut resolved = CharFmt::default();
                resolved.overlay(&p_char);
                resolved.overlay(&parse_char_attrs(child)?);
                let first = runs.len() == first_run;
                runs.push(make_run(text, &resolved, &para, align, fonts, first)?);
            }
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

pub(crate) fn parse_tlf_text(node: Node) -> Option<TextData> {
    if attr(node, "variableName").is_some_and(|v| !v.is_empty()) {
        return None;
    }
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
    flow_allowed.push("version");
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
    Some(TextData {
        dynamic: false,
        width: (right - left) as f64 / 20.0,
        height: (bottom - top) as f64 / 20.0,
        runs,
        raw_attrs: raw_attrs(node),
    })
}
