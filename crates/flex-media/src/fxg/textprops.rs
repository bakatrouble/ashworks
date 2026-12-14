//! Java `generateProperties` (FlexFXG2SWFTranscoder.java:936-968):
//! complex child property nodes (`link*Format` TextLayoutFormat) and
//! content-node kind recognition for ATE generation. Split from
//! `textgen.rs` to keep each module below the layout line cap.

use super::text::{TextChild, TextTree};
use super::textgen::{AttrAction, VarInfo, VarKind, Vars, classify_attr};
use std::fmt::Write as _;

pub(super) fn kind_of(name: &str) -> Option<VarKind> {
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
pub(super) fn flatten_content<'a>(children: &'a [TextChild], out: &mut Vec<&'a TextChild>) {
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

/// Emit Java `generateProperties` (FlexFXG2SWFTranscoder.java:936-968):
/// complex child property nodes (`link*Format` TextLayoutFormat) get a
/// fresh `tlfElement` var (Variables TEXT_LAYOUT_FORMAT, :1228-1231)
/// and are assigned on the parent; the root RichText case prefixes
/// `.textFlow` (`:949-958`).
pub(super) fn generate_properties(
    node: &TextTree,
    info: &VarInfo,
    vars: &mut Vars,
    buf: &mut String,
) {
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
                let _ = write!(buf, "        tlfElement.{name} = \"{value}\";\r\n");
            }
        }
        let target = if node.name == "RichText" {
            format!("{}.textFlow", info.element_var)
        } else {
            info.element_var.clone()
        };
        let _ = write!(buf, "        {target}.{property} = tlfElement;\r\n");
    }
}

/// Java DOM complex-property child names: `linkNormalFormat`,
/// `linkHoverFormat`, `linkActiveFormat` (FXGConstants.java:93-95,
/// DivNode.java:84-143, RichTextNode.java:556-604). Their child
/// node is a `TextLayoutFormat` (VarKind::RichText marker stands in
/// for the dedicated TLF variable kind).
pub(super) fn link_property(node: &TextTree) -> Option<&'static str> {
    match node.name.as_str() {
        "linkNormalFormat" => Some("linkNormalFormat"),
        "linkHoverFormat" => Some("linkHoverFormat"),
        "linkActiveFormat" => Some("linkActiveFormat"),
        _ => None,
    }
}
