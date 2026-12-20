//! Document-tree collection passes: prefix maps, hoisted specials,
//! root-shape predicates.
//!
//! Split from the document root walker so each file stays under the
//! layout line cap.

use crate::dom::{Attribute, Node};

use super::super::builder_dispatch::ROOT_BINDING_MESSAGE;
use super::super::exprs::attr_value;
use super::super::model::ValidationError;
use super::super::values::{
    ParsedValue, is_binding_value, parse_boolean, parse_class_name, parse_number, parse_percentage,
    parse_uint,
};
use super::super::{Codegen, StyleBlock};

impl Codegen<'_> {
    fn swf_error(&mut self, line: u32, message: String) {
        self.validation_errors
            .push(ValidationError { line, message });
    }

    fn record_swf_part(&mut self, key: &str, value: &str) {
        let part = format!("{key}='{value}'");
        if !self.swf_parts.iter().any(|p| p.starts_with(key)) {
            self.swf_parts.push(part);
        }
    }

    /// `DocumentBuilder.parseRootAttributes` (DocumentBuilder.java:
    /// 944-1180) via `RootAttributeParser` (:1185-1233): root
    /// `[SWF]`/special attributes are parsed by type (uint, color,
    /// boolean, number-or-percentage) with positioned errors, the
    /// normalized values land in the `TreeMap` varmap, and bindings
    /// are rejected. Returns `true` when fully consumed (special
    /// attributes, and percentage dimensions whose attribute Java
    /// removes from the node, :1063-1075/:1092-1106).
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per parseRootAttributes special, mirroring the reference"
    )]
    pub(super) fn record_swf_attr(&mut self, attr: &Attribute, line: u32) -> bool {
        let name = attr.name.as_str();
        let value = &attr.value;
        let binding = is_binding_value(value);
        let uint_error = |this: &mut Self, ty: &str, text: &str| {
            this.swf_error(
                line,
                format!(
                    "Initializer for '{ty}': cannot parse value of type uint from text '{text}'."
                ),
            );
        };
        match name {
            "backgroundColor" => {
                // Ordinary root attribute too (:972-984): records the
                // parsed color but stays assigned below.
                if binding {
                    self.swf_error(line, ROOT_BINDING_MESSAGE.to_string());
                } else if let Some(parsed) = parse_uint(value, true).map(|n| n.to_string()) {
                    self.record_swf_part(name, &parsed);
                } else {
                    uint_error(self, name, value);
                }
                false
            }
            "frameRate" | "scriptRecursionLimit" | "scriptTimeLimit" => {
                if binding {
                    self.swf_error(line, ROOT_BINDING_MESSAGE.to_string());
                } else if let Some(parsed) = parse_uint(value, false).map(|n| n.to_string()) {
                    self.record_swf_part(name, &parsed);
                } else {
                    uint_error(self, name, value);
                }
                true
            }
            "useDirectBlit" | "useGPU" => {
                if binding {
                    self.swf_error(line, ROOT_BINDING_MESSAGE.to_string());
                } else if let Some(parsed) = parse_boolean(value) {
                    self.record_swf_part(name, if parsed { "true" } else { "false" });
                } else {
                    self.swf_error(
                        line,
                        format!("Initializer for '{name}': cannot parse value of type Boolean from text '{value}'."),
                    );
                }
                true
            }
            "pageTitle" => {
                self.record_swf_part(name, value);
                true
            }
            "usePreloader" => {
                if binding {
                    self.swf_error(line, ROOT_BINDING_MESSAGE.to_string());
                } else if parse_boolean(value).is_none() {
                    self.swf_error(
                        line,
                        format!("Initializer for '{name}': cannot parse value of type Boolean from text '{value}'."),
                    );
                }
                true
            }
            "preloader" => {
                if parse_class_name(value).is_none() {
                    self.swf_error(
                        line,
                        format!(
                            "Invalid class name '{value}' specified for 'preloader' attribute."
                        ),
                    );
                }
                true
            }
            "runtimeDPIProvider" => {
                if parse_class_name(value).is_none() {
                    self.swf_error(
                        line,
                        format!("Invalid class name '{value}' specified for 'runtimeDPIProvider' attribute."),
                    );
                }
                true
            }
            "splashScreenImage" => {
                // `generateLoaderInfo` arm (DocumentBuilder.java:
                // 1295-1318): @Embed values defer to loader embed
                // handling; plain values must be class names.
                let trimmed = value.trim();
                if !trimmed.starts_with("@Embed(") && parse_class_name(value).is_none() {
                    self.swf_error(
                        line,
                        format!("Invalid class name '{value}' specified for 'splashScreenImage' attribute."),
                    );
                }
                true
            }
            "theme" => {
                self.swf_error(line, "Please set your theme in the compiler configuration options; the 'theme' attribute is no longer supported in MXML documents.".to_string());
                true
            }
            "rsl" => {
                self.swf_error(line, "Please specify runtime shared libraries in the compiler configuration options; the 'rsl' attribute is no longer supported in MXML documents.".to_string());
                true
            }
            "lib" => {
                self.swf_error(line, "Please specify libraries through the compiler configuration options; the 'lib' attribute is no longer supported in MXML documents.".to_string());
                true
            }
            "width" | "height" => self.root_dimension(attr, line),
            _ => false,
        }
    }

    /// Application-only width/height (`isApplication`,
    /// StandardDefs.java:709-714; percent removal :1040-1110).
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java Double.intValue() truncates toward zero for SWF dimensions"
    )]
    fn root_dimension(&mut self, attr: &Attribute, line: u32) -> bool {
        let name = attr.name.as_str();
        let value = &attr.value;
        let is_application = self.super_class.as_deref().is_some_and(|class| {
            let info = self.component_info_for(class);
            super::super::names::is_assignable_to(class, info.as_ref(), "mx.core.Application")
                || super::super::names::is_assignable_to(
                    class,
                    info.as_ref(),
                    "spark.components.Application",
                )
        });
        if !is_application {
            return false;
        }
        if is_binding_value(value) {
            self.swf_error(line, ROOT_BINDING_MESSAGE.to_string());
            return false;
        }
        if value.contains('%') {
            if parse_percentage(value).is_some() {
                let rendered = if value.ends_with('%') {
                    value.clone()
                } else {
                    format!("{value}%")
                };
                self.record_swf_part(&format!("{name}Percent"), &rendered);
                return true;
            }
            self.swf_error(
                line,
                format!("Initializer for '{name}': invalid percentage expression: {value}."),
            );
            return false;
        }
        let parsed_int = match parse_number(value, false) {
            Some(ParsedValue::Double(n)) => Some(n as i64),
            Some(ParsedValue::Int(n)) => Some(i64::from(n)),
            _ => None,
        };
        if let Some(parsed) = parsed_int {
            self.record_swf_part(name, &format!("{parsed}"));
        } else {
            self.swf_error(
                line,
                format!("Initializer for '{name}': cannot parse value of type Number from text '{value}'."),
            );
        }
        false
    }

    /// The single `[SWF(...)]` metadata line (`buildSwfMetadata`,
    /// DocumentBuilder.java:914-939 over the `TreeMap` varmap:
    /// keys in natural order); `None` when no SWF attrs were authored.
    pub(crate) fn swf_metadata_line(&self) -> Option<genco_lang_as3::Tokens> {
        if self.swf_parts.is_empty() {
            return None;
        }
        let mut parts: Vec<&str> = self.swf_parts.iter().map(String::as_str).collect();
        parts.sort_by(|a, b| {
            a.split('=')
                .next()
                .unwrap_or_default()
                .cmp(b.split('=').next().unwrap_or_default())
        });
        let mut tokens = super::super::genco_render::raw("[SWF( ");
        let part_tokens: Vec<genco_lang_as3::Tokens> = parts
            .iter()
            .map(|part| super::super::genco_render::raw(part))
            .collect();
        tokens.append(super::super::genco_render::join_tokens(&part_tokens, ", "));
        tokens.append(")]");
        Some(tokens)
    }

    /// Seed the prefix map from the root element's `xmlns`
    /// declarations (first wins): attribute-only prefixes never
    /// appear on element tags for `collect_prefixes` to see.
    pub(crate) fn seed_root_prefixes(&mut self, decls: &[(String, String)]) {
        let seeds: Vec<(String, String)> = decls
            .iter()
            .filter(|(p, _)| !p.is_empty() && !self.prefix_ns.iter().any(|(q, _)| q == p))
            .cloned()
            .collect();
        self.prefix_ns.extend(seeds);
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
            | Node::Declarations { children, .. }
            | Node::State { children, .. }
            | Node::Array { children, .. }
            | Node::Request { children, .. }
            | Node::Model { children, .. }
            | Node::Xml { children, .. }
            | Node::XmlList { children, .. }
            | Node::Vector { children, .. }
            | Node::Library { children, .. }
            | Node::Definition { children, .. }
            | Node::Private { children, .. }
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
                Node::Script {
                    attributes, text, ..
                } => {
                    // `SyntaxAnalyzer.script` (`SyntaxAnalyzer.java:
                    // 591-627`): a `source` script's inline body is
                    // ignored and the generated class carries
                    // `include "…";` (the ASC include expansion in
                    // the driver splices the fragment, exactly like
                    // the reference `Parser.java:4780-4828`).
                    if let Some(src) = attr_value(attributes, "source") {
                        self.scripts.push(format!(
                            "include \"{}\";",
                            super::super::values::escape_as3_string(&src)
                        ));
                    } else {
                        self.scripts.push(text.clone());
                    }
                }
                Node::Metadata { text, .. } => {
                    self.metadata.push(super::super::genco_render::raw(text));
                }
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
                | Node::Declarations { children, .. }
                | Node::State { children, .. }
                | Node::Array { children, .. }
                | Node::Request { children, .. }
                | Node::Model { children, .. }
                | Node::Xml { children, .. }
                | Node::XmlList { children, .. }
                | Node::Vector { children, .. }
                | Node::Library { children, .. }
                | Node::Definition { children, .. }
                | Node::DesignLayer { children, .. }
                | Node::InlineComponent { children, .. }
                | Node::RemoteObject { children, .. }
                | Node::WebService { children, .. }
                | Node::Operation { children, .. }
                | Node::Method { children, .. }
                | Node::Arguments { children, .. }
                | Node::HttpService { children, .. } => self.collect_specials(children),
                // `Node::Private` deliberately falls through: Private
                // subtrees are design-time only (scanner skips their
                // contents, `MxmlScanner.java:300-313`; builder skips
                // the node, `DocumentBuilder.java:778-781`), so nothing
                // inside may hoist into the generated class (the parser
                // already empties the subtree; not recurring here keeps
                // generation correct for any DOM shape).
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
