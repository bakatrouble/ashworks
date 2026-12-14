//! Document-tree collection passes: prefix maps, hoisted specials,
//! root-shape predicates.
//!
//! Split from the document root walker so each file stays under the
//! layout line cap.

use crate::dom::{Attribute, Node};

use super::super::names::color_value;

use super::super::exprs::attr_value;
use super::super::{Codegen, StyleBlock};

impl Codegen<'_> {
    /// Record a root `[SWF]`-metadata attribute (`backgroundColor` /
    /// `frameRate` / `height` / `width` / `widthPercent`), first wins
    /// per key. Returns `true` when the attribute is fully consumed
    /// by the metadata (no ctor assignment): `frameRate` always,
    /// percentage widths via `widthPercent`.
    pub(super) fn record_swf_attr(&mut self, attr: &Attribute) -> bool {
        // `backgroundColor`/`frameRate` ride `[SWF]` metadata on any
        // root (Canvas probe); `height`/`width` join it only on
        // Application roots — elsewhere they stay plain assignments.
        // Java `DocumentBuilder` ("Only do the percent logic for
        // Application nodes", `DocumentBuilder.java:1040-1045`) tests
        // `StandardDefs.isApplication` (`StandardDefs.java:709-714`):
        // assignability to `mx.core.Application` or
        // `spark.components.Application`.
        let is_application = self.super_class.as_deref().is_some_and(|class| {
            let info = self.component_info_for(class);
            super::super::names::is_assignable_to(class, info.as_ref(), "mx.core.Application")
                || super::super::names::is_assignable_to(
                    class,
                    info.as_ref(),
                    "spark.components.Application",
                )
        });
        if !is_application && matches!(attr.name.as_str(), "height" | "width") {
            return false;
        }
        let part = match attr.name.as_str() {
            "backgroundColor" => color_value(&attr.value).map(|n| format!("backgroundColor='{n}'")),
            "frameRate" => Some(format!("frameRate='{}'", attr.value)),
            "height" => Some(format!("height='{}'", attr.value)),
            "width" if attr.value.trim().ends_with('%') => {
                Some(format!("widthPercent='{}'", attr.value))
            }
            "width" => Some(format!("width='{}'", attr.value)),
            _ => None,
        };
        let Some(part) = part else { return false };
        let key = part.split('=').next().unwrap_or_default();
        if !self.swf_parts.iter().any(|p| p.starts_with(key)) {
            self.swf_parts.push(part);
        }
        matches!(attr.name.as_str(), "frameRate")
            || (attr.name == "width" && attr.value.trim().ends_with('%'))
    }

    /// The single `[SWF(...)]` metadata line for the recorded root
    /// attrs, in reference order (backgroundColor, frameRate, height,
    /// width/widthPercent); `None` when no SWF attrs were authored.
    pub(crate) fn swf_metadata_line(&self) -> Option<String> {
        if self.swf_parts.is_empty() {
            return None;
        }
        let rank = |part: &str| match part.split('=').next().unwrap_or_default() {
            "backgroundColor" => 0,
            "frameRate" => 1,
            "height" => 2,
            _ => 3,
        };
        let mut parts: Vec<&str> = self.swf_parts.iter().map(String::as_str).collect();
        parts.sort_by_key(|part| rank(part));
        Some(format!("[SWF( {})]", parts.join(", ")))
    }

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
                Node::Style {
                    attributes,
                    text,
                    line,
                } => self.styles.push(StyleBlock {
                    source: attr_value(attributes, "source"),
                    text: text.clone(),
                    line: *line,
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

/// Whether the root takes the `ClassDef.vm` display-object branch
/// (`#if ($doc.isIUIComponent)`, `ClassDef.vm:124`) instead of the
/// non-UIComponent placeholder path: Java `MxmlDocument.getIsIUIComponent`
/// (`MxmlDocument.java:734`) → `StandardDefs.isIUIComponent`
/// (`StandardDefs.java:789-794`), assignability to
/// `mx.core.IUIComponent`. Services, collections and formatters fail
/// that test by ancestry (an `HTTPService` subclass resolves the same
/// way). Without a type table the pre-existing unknown-class shape
/// (visual branch) is kept.
pub(crate) fn is_visual_root(
    class: &str,
    info: Option<&super::super::model::ComponentInfo>,
) -> bool {
    match info {
        Some(info) => {
            super::super::names::is_assignable_to(class, Some(info), "mx.core.IUIComponent")
        }
        None => true,
    }
}

/// `ClassDef.vm` `isIFlexModule` branch (`ClassDef.vm:164`): Java
/// `StandardDefs.isIFlexModule` (`StandardDefs.java:780-785`),
/// assignability to `mx.core.IFlexModule` — which `mx.core.UIComponent`
/// itself implements (`UIComponent.as:1437`), so the reference emits
/// the `moduleFactory` override for applications, modules, and plain
/// containers alike (verified against `mxmlc
/// -keep-generated-actionscript` for `Application`, `Module`, and
/// `Group` roots); only the non-visual placeholder path skips it.
pub(crate) fn is_flex_module_root(
    class: &str,
    info: Option<&super::super::model::ComponentInfo>,
) -> bool {
    match info {
        Some(info) => {
            super::super::names::is_assignable_to(class, Some(info), "mx.core.IFlexModule")
        }
        None => true,
    }
}
