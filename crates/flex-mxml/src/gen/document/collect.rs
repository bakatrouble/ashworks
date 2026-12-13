//! Document-tree collection passes: prefix maps, hoisted specials,
//! root-shape predicates.
//!
//! Split from the document root walker so each file stays under the
//! layout line cap.

use crate::dom::Node;

use super::super::exprs::attr_value;
use super::super::{Codegen, StyleBlock};

impl Codegen<'_> {
    /// Record `prefix → namespace URI` for every element prefix in the
    /// document (first wins); `@namespace` CSS declarations override
    /// later, in `assemble`, since they are authoritative for CSS.
    pub(crate) fn collect_prefixes(&mut self, node: &Node) {
        match node {
            Node::Application { tag, children, .. } | Node::Component { tag, children, .. } => {
                if !tag.prefix.is_empty() && !self.prefix_ns.iter().any(|(p, _)| p == &tag.prefix) {
                    self.prefix_ns
                        .push((tag.prefix.clone(), tag.namespace.clone()));
                }
                for child in children {
                    self.collect_prefixes(child);
                }
            }
            Node::Anonymous { children, .. }
            | Node::Declarations { children }
            | Node::State { children, .. }
            | Node::Array { children, .. }
            | Node::Request { children }
            | Node::Model { children, .. }
            | Node::Xml { children, .. }
            | Node::XmlList { children, .. }
            | Node::Vector { children, .. }
            | Node::Library { children }
            | Node::Definition { children, .. }
            | Node::Private { children }
            | Node::DesignLayer { children, .. }
            | Node::InlineComponent { children, .. }
            | Node::RemoteObject { children, .. }
            | Node::WebService { children, .. }
            | Node::Operation { children, .. }
            | Node::Method { children, .. }
            | Node::Arguments { children, .. }
            | Node::HttpService { children, .. } => {
                for child in children {
                    self.collect_prefixes(child);
                }
            }
            _ => {}
        }
    }

    /// Hoist `Script`/`Metadata` (class members) from anywhere in the
    /// tree; `Style` blocks are recorded for `_StylesInit`, `Binding`
    /// elements are recorded for the DataBinding phase in `assemble`.
    pub(crate) fn collect_specials(&mut self, children: &[Node]) {
        for child in children {
            match child {
                Node::Script { text, .. } => self.scripts.push(text.clone()),
                Node::Metadata { text, .. } => self.metadata.push(text.clone()),
                Node::Style { attributes, text } => self.styles.push(StyleBlock {
                    source: attr_value(attributes, "source"),
                    text: text.clone(),
                }),
                Node::Application { children, .. }
                | Node::Component { children, .. }
                | Node::Anonymous { children, .. }
                | Node::Declarations { children }
                | Node::State { children, .. }
                | Node::Array { children, .. }
                | Node::Request { children }
                | Node::Model { children, .. }
                | Node::Xml { children, .. }
                | Node::XmlList { children, .. }
                | Node::Vector { children, .. }
                | Node::Library { children }
                | Node::Definition { children, .. }
                | Node::Private { children }
                | Node::DesignLayer { children, .. }
                | Node::InlineComponent { children, .. }
                | Node::RemoteObject { children, .. }
                | Node::WebService { children, .. }
                | Node::Operation { children, .. }
                | Node::Method { children, .. }
                | Node::Arguments { children, .. }
                | Node::HttpService { children, .. } => self.collect_specials(children),
                _ => {}
            }
        }
    }
}

/// AS3 classes that are never display objects, so the `ClassDef.vm`
/// display-object branches (`_document` wiring, `moduleFactory` override,
/// `initialize()` override, `_StylesInit`) do not apply — the `.vm`
/// `non-UIComponent` placeholder path instead (plain constructor only).
pub(crate) fn is_visual_root(class: &str) -> bool {
    if class == "mx.rpc.http.mxml.HTTPService" {
        return false;
    }
    if class.starts_with("spark.collections.")
        || class.starts_with("mx.collections.")
        || class.starts_with("spark.formatters.")
    {
        return false;
    }
    true
}

/// `ClassDef.vm` `isIFlexModule` branch. The reference emits the
/// `moduleFactory` override for applications, modules, and plain
/// containers alike (verified against `mxmlc -keep-generated-actionscript`
/// for `Application`, `Module`, and `Group` roots), so every visual root
/// takes the branch; only the non-visual placeholder path skips it.
pub(crate) fn is_flex_module_root(class: &str) -> bool {
    is_visual_root(class)
}
