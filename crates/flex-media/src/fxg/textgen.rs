#![allow(
    clippy::format_push_string,
    reason = "direct port of Java StringBuilder appends in generateTextVariable"
)]
//! Java `FlexFXG2SWFTranscoder` text-generation core: builds the
//! `createText()` body for one text element. See `super::text`.

use super::text::{TextChild, TextTree, format_string};
use super::textattrs::{AttrAction, VarKind, classify_attr};
use std::collections::HashMap;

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

/// Attribute emission in document (first-seen) order, deduped like
/// `Map.put`: first position, last value. Each attribute assigns a
/// distinct property/style on the generated element, so order has
/// no semantic effect.
fn generate_attributes(node: &TextTree, kind: VarKind, info: &VarInfo, buf: &mut String) {
    let mut keys: Vec<String> = Vec::new();
    let mut values: HashMap<String, String> = HashMap::new();
    for (name, value) in &node.attrs {
        if !values.contains_key(name) {
            keys.push(name.clone());
        }
        values.insert(name.clone(), value.clone());
    }
    for name in &keys {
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

/// `linkActiveFormat`/`linkHoverFormat`/`linkNormalFormat`
/// property element names (`TextPropertyNode` delegates whose
/// `TextLayoutFormat` child registers on the parent,
/// `TextPropertyNode.java:56-58`).
fn is_property_name(name: &str) -> bool {
    matches!(
        name,
        "linkActiveFormat" | "linkHoverFormat" | "linkNormalFormat"
    )
}

/// Java `generateProperties` (`FlexFXG2SWFTranscoder.java:936-968`):
/// per property element, generate its `TextLayoutFormat` var and
/// assign it to the parent (through `textFlow` for a `RichText`
/// parent, `:953-958`). Document order (the port's measured
/// phase-out of Java `HashMap` iteration order, see `text.rs`).
/// `None` gates when a property wrapper carries no
/// `TextLayoutFormat` child (Java's DOM throws there instead;
/// addChild placement rules are not modeled by the validator).
fn generate_properties(
    node: &TextTree,
    parent_var: &str,
    rich_text: bool,
    vars: &mut Vars,
    buf: &mut String,
) -> Option<()> {
    for child in &node.children {
        let TextChild::Elem(prop) = child else {
            continue;
        };
        if !is_property_name(&prop.name) {
            continue;
        }
        let fmt_node = prop.children.iter().find_map(|c| match c {
            TextChild::Elem(e) if e.name == "TextLayoutFormat" => Some(e),
            _ => None,
        })?;
        let info = vars.set_var(VarKind::TextLayoutFormat);
        generate_node(fmt_node, VarKind::TextLayoutFormat, &info, vars, buf)?;
        if rich_text {
            buf.push_str(&format!(
                "        {}.textFlow.{} = {};\r\n",
                parent_var, prop.name, info.element_var
            ));
        } else {
            buf.push_str(&format!(
                "        {}.{} = {};\r\n",
                parent_var, prop.name, info.element_var
            ));
        }
    }
    Some(())
}

/// Text child push (`:842-847`): whitespace-only text is skipped
/// outside inline leaves.
fn push_text_child(parent_name: &str, info: &VarInfo, text: &str, buf: &mut String) -> Option<()> {
    let inline_leaf = matches!(parent_name, "span" | "a" | "tcy");
    if !inline_leaf && text.trim().is_empty() {
        return Some(());
    }
    let content = info.content_var.as_ref()?;
    buf.push_str(&format!(
        "        {content}.push({});\r\n",
        format_string(text)
    ));
    Some(())
}

/// Java `generateTextVariable` with the caller's `setVar` result
/// already taken (Java increments exactly once per node).
/// Returns `None` for the contained gates: `img` embed
/// generation and unknown or nested-richtext content elements.
fn generate_node(
    node: &TextTree,
    kind: VarKind,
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
    // Properties before children, except on a RichText node
    // where they generate after the content assignment
    // (`:801-802,919-922`); property elements are not content
    // children.
    let is_rich_text = node.name == "RichText";
    if !is_rich_text {
        generate_properties(node, &info.element_var, false, vars, buf)?;
    }
    let content_owned: Vec<TextChild> = node
        .children
        .iter()
        .filter(|c| !matches!(c, TextChild::Elem(e) if is_property_name(&e.name)))
        .cloned()
        .collect();
    let mut flat: Vec<&TextChild> = Vec::new();
    flatten_content(&content_owned, &mut flat);
    for child in flat {
        match child {
            TextChild::Text(text) => {
                push_text_child(&node.name, info, text, buf)?;
            }
            TextChild::Elem(child_node) => {
                if child_node.name == "br" {
                    let content = info.content_var.as_ref()?;
                    buf.push_str(&format!("        {content}.push(new BreakElement());\r\n"));
                    continue;
                }
                let child_kind = kind_of(&child_node.name)?;
                let child_info = vars.set_var(child_kind);
                let content = info.content_var.as_ref()?;
                generate_node(child_node, child_kind, &child_info, vars, buf)?;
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
    if is_rich_text {
        generate_properties(node, &info.element_var, true, vars, buf)?;
    }
    Some(())
}

/// Java `generateRichText` function buffer (the `createText()`
/// body), or `None` when a contained gate fires.
pub(crate) fn generate_rich_text_body(root: &TextTree) -> Option<String> {
    let mut vars = Vars::default();
    let mut buf = String::new();
    let info = vars.set_var(VarKind::RichText);
    generate_node(root, VarKind::RichText, &info, &mut vars, &mut buf)?;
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
