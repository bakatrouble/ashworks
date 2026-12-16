//! TLF format-attribute parsing and object gates for
//! the `DOMTLFText` static subset (see `tlf_text`):
//! char/para format cascades, color parsing, and the
//! tlfTextObject allowlist with per-attr effect checks.

use crate::timeline::attr;
use roxmltree::Node;

pub(crate) const CHAR_ATTRS: &[&str] = &[
    "fontFamily",
    "fontSize",
    "color",
    "fontWeight",
    "fontStyle",
    "textDecoration",
];
pub(crate) const PARA_ATTRS: &[&str] = &[
    "textAlign",
    "direction",
    "textIndent",
    "paragraphStartIndent",
    "paragraphEndIndent",
    "textAlignLast",
];

#[derive(Clone, Default)]
pub(crate) struct CharFmt {
    pub(crate) face: Option<String>,
    pub(crate) size: Option<f64>,
    pub(crate) color: Option<String>,
    pub(crate) bold: Option<bool>,
    pub(crate) italic: Option<bool>,
    pub(crate) underline: Option<bool>,
}

impl CharFmt {
    pub(crate) fn overlay(&mut self, other: &CharFmt) {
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
        if other.underline.is_some() {
            self.underline = other.underline;
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct ParaFmt {
    pub(crate) align: Option<String>,
    pub(crate) ltr: Option<bool>,
    pub(crate) indent: Option<f64>,
    pub(crate) start_indent: Option<f64>,
    pub(crate) end_indent: Option<f64>,
}

impl ParaFmt {
    pub(crate) fn overlay(&mut self, other: &ParaFmt) {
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

pub(crate) fn subset_attrs(node: Node, allowed: &[&str]) -> bool {
    node.attributes().all(|a| allowed.contains(&a.name()))
}

fn parse_color(value: &str) -> Option<String> {
    let hex = value
        .strip_prefix('#')
        .or_else(|| value.strip_prefix("0x"))
        .or_else(|| value.strip_prefix("0X"))?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{hex}"))
}

pub(crate) fn parse_char_attrs(node: Node) -> Option<CharFmt> {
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
    if let Some(v) = attr(node, "textDecoration") {
        fmt.underline = Some(match v {
            "none" => false,
            "underline" => true,
            _ => return None,
        });
    }
    Some(fmt)
}

pub(crate) fn parse_para_attrs(node: Node) -> Option<ParaFmt> {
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

/// Every `tlfTextObject` attribute in the pinned XSD
/// vocabulary; anything else gates the conversion.
/// Listed attrs are each either checked below for
/// understood effect or carry none in our output
/// (metadata/ids, rasterization hints). Non-identity
/// color transforms gate via the effect checks.
const OBJECT_ATTRS: &str = "alphaMultiplier alphaOffset antiAliasType background backgroundAlpha backgroundColor blueMultiplier blueOffset border borderAlpha borderColor borderWidth brightness columnCount columnGap displayAsPassword editPolicy embedFonts firstBaselineOffset greenMultiplier greenOffset markupChildID maxChars multiline paddingBottom paddingLeft paddingLock paddingRight paddingTop redMultiplier redOffset referenceID referenceType text tintColor tintMultiplier type verticalAlign";

pub(crate) fn object_gates(obj: Node) -> Option<()> {
    if !obj
        .attributes()
        .all(|a| OBJECT_ATTRS.split_whitespace().any(|n| n == a.name()))
    {
        return None;
    }
    if attr(obj, "text").is_some() || attr(obj, "displayAsPassword") == Some("true") {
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
        "alphaOffset",
    ] {
        if let Some(v) = attr(obj, name)
            && num(v)? != 0.0
        {
            return None;
        }
    }
    for name in [
        "alphaMultiplier",
        "redMultiplier",
        "greenMultiplier",
        "blueMultiplier",
    ] {
        if let Some(v) = attr(obj, name)
            && (num(v)? - 1.0).abs() > f64::EPSILON
        {
            return None;
        }
    }
    if !matches!(attr(obj, "type"), None | Some("Point" | "Paragraph"))
        || !matches!(
            attr(obj, "editPolicy"),
            None | Some("readOnly" | "readSelect")
        )
    {
        return None;
    }
    // readSelect (SDK `EditingMode`) converts to a
    // dynamic display field, where multiline is field
    // semantics on any container type. readWrite
    // gates: editable input has no landed classic
    // equivalent (corrective follow-up 69). On the
    // static path, multiline=true lands only as
    // Paragraph static multiline (Point static
    // multiline gates, as before).
    let dynamic = attr(obj, "editPolicy") == Some("readSelect");
    if attr(obj, "multiline") == Some("true") && !dynamic && attr(obj, "type") != Some("Paragraph")
    {
        return None;
    }
    // maxChars (xs:nonNegativeInteger) carries to the
    // classic maxCharacters field attr; malformed or
    // out-of-u16-range values gate here.
    if let Some(v) = attr(obj, "maxChars")
        && v.trim().parse::<u16>().is_err()
    {
        return None;
    }
    if attr(obj, "columnCount").is_some_and(|v| v.trim() != "1") {
        return None;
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

pub(crate) fn bound(node: Node, name: &str) -> Option<i64> {
    attr(node, name).map_or(Some(0), |v| v.trim().parse().ok())
}
