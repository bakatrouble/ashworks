#![allow(
    clippy::format_push_string,
    reason = "direct port of Java StringBuilder appends in generateTextVariable"
)]
//! Java `FlexFXG2SWFTranscoder` text-generation core: builds the
//! `createText()` body for one text element. See `super::text`.

use super::text::{TextChild, TextTree, format_string};
use crate::java_hash::hashmap_iteration_order_sized;
use std::collections::HashMap;

/// ATE element kinds the generator instantiates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum VarKind {
    RichText,
    Paragraph,
    Span,
    Div,
    Link,
    Tab,
    Tcy,
}

impl VarKind {
    fn info(
        self,
    ) -> (
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
        bool,
    ) {
        // (element class, element var base, content var base,
        // children property, reusable var)
        match self {
            VarKind::RichText => (
                "RichText",
                "textElement",
                Some("textContent"),
                Some("content"),
                true,
            ),
            VarKind::Paragraph => (
                "ParagraphElement",
                "paragraphElement",
                Some("paragraphContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Span => (
                "SpanElement",
                "spanElement",
                Some("spanContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Div => (
                "DivElement",
                "divElement",
                Some("divContent"),
                Some("mxmlChildren"),
                false,
            ),
            VarKind::Link => (
                "LinkElement",
                "linkElement",
                Some("linkContent"),
                Some("mxmlChildren"),
                true,
            ),
            VarKind::Tab => ("TabElement", "tabElement", None, None, true),
            VarKind::Tcy => (
                "TCYElement",
                "tcyElement",
                Some("tcyContent"),
                Some("mxmlChildren"),
                true,
            ),
        }
    }
}

/// Java `Variables`: per-kind counters, incremented per `setVar`.
#[derive(Debug, Default)]
struct Vars {
    counts: HashMap<VarKind, usize>,
}

struct VarInfo {
    element_var: String,
    content_var: Option<String>,
    children_var: Option<&'static str>,
    class: &'static str,
    declared: bool,
}

impl Vars {
    fn set_var(&mut self, kind: VarKind) -> VarInfo {
        let (class, elem_base, content_base, children_var, reusable) = kind.info();
        let count = self.counts.entry(kind).or_insert(0);
        *count += 1;
        let count = *count;
        if reusable {
            VarInfo {
                element_var: elem_base.to_string(),
                content_var: content_base.map(str::to_string),
                children_var,
                class,
                declared: count <= 1,
            }
        } else {
            VarInfo {
                element_var: format!("{elem_base}{count}"),
                content_var: content_base.map(|base| format!("{base}{count}")),
                children_var,
                class,
                declared: true,
            }
        }
    }
}

/// Text-format attributes by node family (Java DOM switches).
const LEAF_FORMAT: &[&str] = &[
    "alignmentBaseline",
    "backgroundAlpha",
    "backgroundColor",
    "baselineShift",
    "breakOpportunity",
    "color",
    "digitCase",
    "digitWidth",
    "dominantBaseline",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "kerning",
    "ligatureLevel",
    "lineHeight",
    "lineThrough",
    "locale",
    "textAlpha",
    "textDecoration",
    "textRotation",
    "trackingLeft",
    "trackingRight",
    "typographicCase",
    "whiteSpaceCollapse",
];
const PARAGRAPH_FORMAT: &[&str] = &[
    "direction",
    "justificationRule",
    "justificationStyle",
    "leadingModel",
    "paragraphEndIndent",
    "paragraphSpaceAfter",
    "paragraphSpaceBefore",
    "paragraphStartIndent",
    "tabStops",
    "textAlign",
    "textAlignLast",
    "textIndent",
    "textJustify",
];
const BLOCK_FORMAT: &[&str] = &[
    "blockProgression",
    "columnCount",
    "columnGap",
    "columnWidth",
    "firstBaselineOffset",
    "lineBreak",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "verticalAlign",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttrAction {
    DirectQuoted,
    DirectUnquoted,
    Style,
    Skip,
}

fn in_any(attr: &str, lists: &[&[&str]]) -> bool {
    lists.iter().any(|list| list.contains(&attr))
}

fn classify_attr(kind: VarKind, attr: &str) -> AttrAction {
    match kind {
        VarKind::RichText => {
            // Measured on the reference: graphic properties assign
            // directly (numbers/booleans unquoted, id quoted),
            // format attributes become styles.
            match attr {
                "x" | "y" | "width" | "height" | "alpha" | "visible" | "scaleX" | "scaleY"
                | "rotation" => AttrAction::DirectUnquoted,
                "id" | "name" | "blendMode" => AttrAction::DirectQuoted,
                _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT, BLOCK_FORMAT]) => {
                    AttrAction::Style
                }
                _ => AttrAction::Skip,
            }
        }
        VarKind::Span | VarKind::Tab | VarKind::Tcy => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if LEAF_FORMAT.contains(&attr) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Link => match attr {
            "id" | "href" => AttrAction::DirectQuoted,
            _ if LEAF_FORMAT.contains(&attr) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Paragraph => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT]) => AttrAction::DirectQuoted,
            _ => AttrAction::Skip,
        },
        VarKind::Div => match attr {
            "id" => AttrAction::DirectQuoted,
            _ if in_any(attr, &[LEAF_FORMAT, PARAGRAPH_FORMAT, BLOCK_FORMAT]) => {
                AttrAction::DirectQuoted
            }
            _ => AttrAction::Skip,
        },
    }
}

/// Java `generateAttributes` iteration: attributes in
/// `HashMap(4)` bucket order (insertion = document order).
fn generate_attributes(node: &TextTree, kind: VarKind, info: &VarInfo, buf: &mut String) {
    // Dedup like `Map.put`: first position, last value.
    let mut keys: Vec<String> = Vec::new();
    let mut values: HashMap<String, String> = HashMap::new();
    for (name, value) in &node.attrs {
        if !values.contains_key(name) {
            keys.push(name.clone());
        }
        values.insert(name.clone(), value.clone());
    }
    for idx in hashmap_iteration_order_sized(&keys, 4) {
        let name = &keys[idx];
        let value = &values[name.as_str()];
        match classify_attr(kind, name) {
            AttrAction::DirectQuoted => {
                buf.push_str(&format!(
                    "        {}.{} = \"{}\";\r\n",
                    info.element_var, name, value
                ));
            }
            AttrAction::DirectUnquoted => {
                buf.push_str(&format!(
                    "        {}.{} = {};\r\n",
                    info.element_var, name, value
                ));
            }
            AttrAction::Style => {
                buf.push_str(&format!(
                    "        {}.setStyle(\"{}\", \"{}\");\r\n",
                    info.element_var, name, value
                ));
            }
            AttrAction::Skip => {}
        }
    }
}

fn kind_of(name: &str) -> Option<VarKind> {
    match name {
        "p" => Some(VarKind::Paragraph),
        "div" => Some(VarKind::Div),
        "span" => Some(VarKind::Span),
        "a" => Some(VarKind::Link),
        "tab" => Some(VarKind::Tab),
        "tcy" => Some(VarKind::Tcy),
        _ => None,
    }
}

/// Flatten `<content>` wrappers out of a child list.
fn flatten_content<'a>(children: &'a [TextChild], out: &mut Vec<&'a TextChild>) {
    for child in children {
        match child {
            TextChild::Elem(node) if node.name == "content" => {
                flatten_content(&node.children, out);
            }
            other => out.push(other),
        }
    }
}

/// Java `generateTextVariable` with the caller's `setVar` result
/// already taken (Java increments exactly once per node).
/// Returns `None` for the contained gates: `img` embed
/// generation, `link*Format` properties on the root, and unknown
/// or nested-richtext content elements.
fn generate_node(
    node: &TextTree,
    kind: VarKind,
    is_root: bool,
    info: &VarInfo,
    vars: &mut Vars,
    buf: &mut String,
) -> Option<()> {
    if info.declared {
        buf.push_str(&format!(
            "        var {}:{} = new {}();\r\n",
            info.element_var, info.class, info.class
        ));
    } else {
        buf.push_str(&format!(
            "        {} = new {}();\r\n",
            info.element_var, info.class
        ));
    }
    if let Some(content) = &info.content_var {
        if info.declared {
            buf.push_str(&format!("        var {content}:Array = [];\r\n"));
        } else {
            buf.push_str(&format!("        {content} = [];\r\n"));
        }
    }
    generate_attributes(node, kind, info, buf);
    // Complex link-format child properties (link*Format) are assigned
    // BEFORE content for non-RichText nodes (Java generateTextVariable
    // :799-802), after content for RichText (:919-922). The reference
    // keep-generated output pins `divElement1.linkNormalFormat` before
    // `divElement1.mxmlChildren`.
    if !is_root || node.name != "RichText" {
        generate_properties(node, &info, vars, buf);
    }
    // Other element children outside <content> on the root remain
    // unsupported (complex link formats are handled above).
    if is_root {
        for child in &node.children {
            if let TextChild::Elem(child_node) = child
                && child_node.name != "content"
                && link_property(child_node).is_none()
            {
                return None;
            }
        }
    }
    let mut flat: Vec<&TextChild> = Vec::new();
    flatten_content(&node.children, &mut flat);
    for child in flat {
        match child {
            TextChild::Text(text) => {
                let inline_leaf = matches!(node.name.as_str(), "span" | "a" | "tcy");
                if !inline_leaf && text.trim().is_empty() {
                    continue;
                }
                let content = info.content_var.as_ref()?;
                buf.push_str(&format!(
                    "        {content}.push({});\r\n",
                    format_string(text)
                ));
            }
            TextChild::Elem(child_node) => {
                if child_node.name == "br" {
                    let content = info.content_var.as_ref()?;
                    buf.push_str(&format!("        {content}.push(new BreakElement());\r\n"));
                    continue;
                }
                if link_property(child_node).is_some() {
                    // Complex property nodes are not display-list children.
                    continue;
                }
                let child_kind = kind_of(&child_node.name)?;
                let child_info = vars.set_var(child_kind);
                let content = info.content_var.as_ref()?;
                generate_node(child_node, child_kind, false, &child_info, vars, buf)?;
                buf.push_str(&format!(
                    "        {content}.push({});\r\n",
                    child_info.element_var
                ));
            }
        }
    }
    if let (Some(children_var), Some(content)) = (info.children_var, &info.content_var) {
        buf.push_str(&format!(
            "        {}.{} = {};\r\n",
            info.element_var, children_var, content
        ));
    }
    generate_properties(node, &info, vars, buf);
    Some(())
}

/// Emit Java `generateProperties` (FlexFXG2SWFTranscoder.java:936-968):
/// complex child property nodes (`link*Format` TextLayoutFormat) get a
/// fresh `tlfElement` var (Variables TEXT_LAYOUT_FORMAT, :1228-1231)
/// and are assigned on the parent; the root RichText case prefixes
/// `.textFlow` (`:949-958`).
fn generate_properties(node: &TextTree, info: &VarInfo, vars: &mut Vars, buf: &mut String) {
    for child in &node.children {
        let TextChild::Elem(prop) = child else {
            continue;
        };
        let Some(property) = link_property(prop) else {
            continue;
        };
        let _ = vars.set_var(VarKind::RichText);
        buf.push_str("        var tlfElement:TextLayoutFormat = new TextLayoutFormat();\r\n");
        for (name, value) in &prop.attrs {
            if classify_attr(VarKind::Span, name) == AttrAction::DirectQuoted {
                buf.push_str(&format!("        tlfElement.{name} = \"{value}\";\r\n"));
            }
        }
        let target = if node.name == "RichText" {
            format!("{}.textFlow", info.element_var)
        } else {
            info.element_var.clone()
        };
        buf.push_str(&format!("        {target}.{property} = tlfElement;\r\n"));
    }
}

/// Java DOM complex-property child names: `linkNormalFormat`,
/// `linkHoverFormat`, `linkActiveFormat` (FXGConstants.java:93-95,
/// DivNode.java:84-143, RichTextNode.java:556-604). Their child
/// node is a `TextLayoutFormat` (VarKind::RichText marker stands in
/// for the dedicated TLF variable kind).
fn link_property(node: &TextTree) -> Option<&'static str> {
    match node.name.as_str() {
        "linkNormalFormat" => Some("linkNormalFormat"),
        "linkHoverFormat" => Some("linkHoverFormat"),
        "linkActiveFormat" => Some("linkActiveFormat"),
        _ => None,
    }
}

/// Java `generateRichText` function buffer (the `createText()`
/// body), or `None` when a contained gate fires.
pub(crate) fn generate_rich_text_body(root: &TextTree) -> Option<String> {
    let mut vars = Vars::default();
    let mut buf = String::new();
    let info = vars.set_var(VarKind::RichText);
    generate_node(root, VarKind::RichText, true, &info, &mut vars, &mut buf)?;
    buf.push_str("        _richTextComponent = textElement;\r\n");
    buf.push_str("        addChild(textElement);\r\n");
    buf.push_str("        var addHandler:Function = function(event:Event):void\r\n");
    buf.push_str("        {\r\n");
    buf.push_str("            removeEventListener(Event.ADDED_TO_STAGE, addHandler);\r\n\r\n");
    buf.push_str("            // If we don't have a module factory by now then use the root\r\n");
    buf.push_str("            if (moduleFactory == null && root is IFlexModuleFactory)\r\n");
    buf.push_str("                moduleFactory = IFlexModuleFactory(root);\r\n");
    buf.push_str("        };\r\n");
    buf.push_str("        addEventListener(Event.ADDED_TO_STAGE, addHandler);\r\n");
    Some(buf)
}
