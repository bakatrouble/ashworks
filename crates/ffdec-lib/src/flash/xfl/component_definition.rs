// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ComponentDefinition.java`
//! (`flash/xfl/ComponentDefinition.java:37-166`):
//! authoring schemas of the standard Smart
//! Clips and components shipped with Flash 5,
//! MX and CS6 (Inspector metadata only).
//!
//! The definition XMLs are embedded copies of
//! the FFDec `flash/xfl` resources (same
//! LGPL-3.0-or-later license; provenance
//! comment at the top of each file under
//! `resources/`).
//!
//! Deviation: Java filters definitions by
//! `variantClass` presence in the SWF's script
//! packs (`ComponentDefinition.java:152-155`);
//! that check needs the ABC indexing lane, so
//! the port loads unfiltered maps and exposes
//! [`ComponentDefinition::variant_class`] for
//! the caller-side filter.

use std::collections::BTreeMap;

/// AS3 component definitions (Java
/// `component_definitions.xml`).
pub const COMPONENT_DEFINITIONS_XML: &str = include_str!("resources/component_definitions.xml");
/// AS2 (compiled MX04+) component definitions
/// (Java `as2_component_definitions.xml`).
pub const AS2_COMPONENT_DEFINITIONS_XML: &str =
    include_str!("resources/as2_component_definitions.xml");
/// AS2 SWC declarations (Java
/// `as2_swc_definitions.xml`).
pub const AS2_SWC_DEFINITIONS_XML: &str = include_str!("resources/as2_swc_definitions.xml");
/// AS1/Flash MX component definitions (Java
/// `as1_component_definitions.xml`).
pub const AS1_COMPONENT_DEFINITIONS_XML: &str =
    include_str!("resources/as1_component_definitions.xml");
/// Flash 5 Smart Clip definitions (Java
/// `f5_smartclip_definitions.xml`).
pub const F5_SMARTCLIP_DEFINITIONS_XML: &str =
    include_str!("resources/f5_smartclip_definitions.xml");
/// Standard component asset names (Java
/// `component_assets.xml`, consumed by the
/// `ComponentLibrary` port).
pub const COMPONENT_ASSETS_XML: &str = include_str!("resources/component_assets.xml");

/// One component icon schema (Java
/// `ComponentDefinition.Icon`,
/// `ComponentDefinition.java:63-76`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ComponentIcon {
    /// Icon resource path (Java `resource`).
    pub resource: String,
    /// Icon attributes in Java read order
    /// (`rowByteCount`, `colorDepth`, `width`,
    /// `height`, `frameRight`, `frameBottom`,
    /// `isTransparent`).
    pub attributes: BTreeMap<String, String>,
}

/// One component parameter schema (Java
/// `ComponentDefinition.Parameter`,
/// `ComponentDefinition.java:78-99`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ComponentParameter {
    /// Parameter id (Java `id`).
    pub id: String,
    /// Parameter type (Java `type`).
    pub parameter_type: String,
    /// Default value (Java `defaultValue`).
    pub default_value: String,
    /// Parameter attributes in Java read order
    /// (`name`, `variable`, `category`,
    /// `verbose`, `defaultValue`, `enumeration`,
    /// `type`).
    pub attributes: BTreeMap<String, String>,
}

/// One component definition (Java
/// `ComponentDefinition`,
/// `ComponentDefinition.java:40-61`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ComponentDefinition {
    /// Component name (Java `name`).
    pub name: String,
    /// Compiled flag (Java `compiled`).
    pub compiled: bool,
    /// Legacy flag (Java `legacy`).
    pub legacy: bool,
    /// Smart Clip flag (Java `smartClip`).
    pub smart_clip: bool,
    /// Runtime signature (Java
    /// `runtimeSignature`).
    pub runtime_signature: String,
    /// Description (Java `description`).
    pub description: String,
    /// Export name (Java `exportName`, default
    /// `name`).
    pub export_name: String,
    /// Class name (Java `className`).
    pub class_name: String,
    /// Minimum player version (Java
    /// `minimumPlayerVersion`).
    pub minimum_player_version: String,
    /// Authoring width (Java `width`).
    pub width: i32,
    /// Authoring height (Java `height`).
    pub height: i32,
    /// Comma-separated required classes (Java
    /// `requiredClasses`).
    pub required_classes: String,
    /// Variant class gate (Java `variantClass`
    /// attribute read in `load`,
    /// `ComponentDefinition.java:151`).
    pub variant_class: String,
    /// Icon schema, when present.
    pub icon: Option<ComponentIcon>,
    /// Icon id (Java `iconId`).
    pub icon_id: String,
    /// Parameters by id, in file order (Java
    /// `parameters` LinkedHashMap).
    pub parameters: Vec<ComponentParameter>,
}

fn attr<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> &'a str {
    node.attribute(name).unwrap_or("")
}

fn parse_icon(node: roxmltree::Node) -> ComponentIcon {
    let mut attributes = BTreeMap::new();
    for name in [
        "rowByteCount",
        "colorDepth",
        "width",
        "height",
        "frameRight",
        "frameBottom",
        "isTransparent",
    ] {
        if let Some(value) = node.attribute(name) {
            attributes.insert(name.to_string(), value.to_string());
        }
    }
    ComponentIcon {
        resource: attr(node, "resource").to_string(),
        attributes,
    }
}

fn parse_parameter(node: roxmltree::Node) -> ComponentParameter {
    let mut attributes = BTreeMap::new();
    for name in [
        "name",
        "variable",
        "category",
        "verbose",
        "defaultValue",
        "enumeration",
        "type",
    ] {
        if let Some(value) = node.attribute(name) {
            attributes.insert(name.to_string(), value.to_string());
        }
    }
    ComponentParameter {
        id: attr(node, "id").to_string(),
        parameter_type: attr(node, "type").to_string(),
        default_value: attr(node, "defaultValue").to_string(),
        attributes,
    }
}

fn parse_definition(node: roxmltree::Node) -> ComponentDefinition {
    let name = attr(node, "name").to_string();
    let mut icon = None;
    let mut parameters = Vec::new();
    for child in node.children().filter(roxmltree::Node::is_element) {
        match child.tag_name().name() {
            "parameter" => parameters.push(parse_parameter(child)),
            "icon" => icon = Some(parse_icon(child)),
            _ => {}
        }
    }
    ComponentDefinition {
        export_name: if node.attribute("exportName").is_some() {
            attr(node, "exportName").to_string()
        } else {
            name.clone()
        },
        name,
        compiled: attr(node, "compiled") == "true",
        legacy: attr(node, "legacy") == "true",
        smart_clip: attr(node, "smartClip") == "true",
        runtime_signature: attr(node, "runtimeSignature").to_string(),
        description: attr(node, "description").to_string(),
        class_name: attr(node, "className").to_string(),
        minimum_player_version: attr(node, "minimumPlayerVersion").to_string(),
        width: attr(node, "width").parse().unwrap_or(0),
        height: attr(node, "height").parse().unwrap_or(0),
        required_classes: attr(node, "requiredClasses").to_string(),
        variant_class: attr(node, "variantClass").to_string(),
        icon,
        icon_id: attr(node, "iconId").to_string(),
        parameters,
    }
}

/// Parse a `<components>` document into
/// definitions keyed by class name (Java
/// `load`, `ComponentDefinition.java:140-166`;
/// map key is `className`).
///
/// # Errors
/// XML syntax errors from the embedded
/// resources surface as parse errors.
pub fn parse_definitions(xml: &str) -> Result<BTreeMap<String, ComponentDefinition>, String> {
    let document =
        roxmltree::Document::parse(xml).map_err(|e| format!("component definitions: {e}"))?;
    let root = document.root_element();
    let mut definitions = BTreeMap::new();
    for child in root.children().filter(roxmltree::Node::is_element) {
        if child.tag_name().name() == "component" {
            let definition = parse_definition(child);
            definitions.insert(definition.class_name.clone(), definition);
        }
    }
    Ok(definitions)
}

/// AS3 definitions (Java
/// `ComponentDefinition.load(swf)`,
/// `ComponentDefinition.java:140-142`).
///
/// # Errors
/// See [`parse_definitions`].
pub fn load_as3_definitions() -> Result<BTreeMap<String, ComponentDefinition>, String> {
    parse_definitions(COMPONENT_DEFINITIONS_XML)
}

/// AS2 definitions (Java
/// `As2ComponentConverter.java:152`).
///
/// # Errors
/// See [`parse_definitions`].
pub fn load_as2_definitions() -> Result<BTreeMap<String, ComponentDefinition>, String> {
    parse_definitions(AS2_COMPONENT_DEFINITIONS_XML)
}

/// AS1 definitions (Java
/// `As2ComponentConverter.java:153`).
///
/// # Errors
/// See [`parse_definitions`].
pub fn load_as1_definitions() -> Result<BTreeMap<String, ComponentDefinition>, String> {
    parse_definitions(AS1_COMPONENT_DEFINITIONS_XML)
}

/// Flash 5 Smart Clip definitions (Java
/// `As2ComponentConverter.java:154`).
///
/// # Errors
/// See [`parse_definitions`].
pub fn load_f5_definitions() -> Result<BTreeMap<String, ComponentDefinition>, String> {
    parse_definitions(F5_SMARTCLIP_DEFINITIONS_XML)
}

/// One SWC declaration dependency edge (Java
/// `As2ComponentConverter.collectDependencies`,
/// `As2ComponentConverter.java:260-273`: the
/// `IncludesItem`/`ExportAfterItem` names of
/// the named `SwcItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SwcDeclaration {
    /// Declaration name (Java `name`).
    pub name: String,
    /// Intrinsic class (Java `intrinsicClass`).
    pub intrinsic_class: String,
    /// Dependency names in file order.
    pub dependencies: Vec<String>,
}

/// Parse `as2_swc_definitions.xml` declarations
/// (Java `As2ComponentConverter.java:111-121`:
/// `SwcItem` elements keyed by `name`).
///
/// # Errors
/// XML syntax errors.
pub fn parse_swc_declarations(xml: &str) -> Result<BTreeMap<String, SwcDeclaration>, String> {
    let document = roxmltree::Document::parse(xml).map_err(|e| format!("swc definitions: {e}"))?;
    let mut declarations = BTreeMap::new();
    for node in document
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "SwcItem")
    {
        let name = attr(node, "name").to_string();
        let mut dependencies = Vec::new();
        for child in node.descendants().filter(|c| c.is_element() && c != &node) {
            if matches!(child.tag_name().name(), "IncludesItem" | "ExportAfterItem") {
                dependencies.push(attr(child, "name").to_string());
            }
        }
        declarations.insert(
            name.clone(),
            SwcDeclaration {
                name,
                intrinsic_class: attr(node, "intrinsicClass").to_string(),
                dependencies,
            },
        );
    }
    Ok(declarations)
}

/// Transitive dependency closure (Java
/// `collectDependencies`,
/// `As2ComponentConverter.java:260-273`).
#[must_use]
pub fn collect_dependencies(
    declarations: &BTreeMap<String, SwcDeclaration>,
    name: &str,
) -> Vec<String> {
    fn visit(
        declarations: &BTreeMap<String, SwcDeclaration>,
        name: &str,
        result: &mut Vec<String>,
    ) {
        if result.iter().any(|n| n == name) {
            return;
        }
        result.push(name.to_string());
        if let Some(declaration) = declarations.get(name) {
            for dependency in &declaration.dependencies {
                visit(declarations, dependency, result);
            }
        }
    }
    let mut result = Vec::new();
    visit(declarations, name, &mut result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_definitions_parse() {
        // ComponentDefinition.java:140-166.
        let as3 = load_as3_definitions().expect("AS3 definitions parse");
        assert!(as3.contains_key("fl.controls.Button"), "{as3:?}");
        let button = &as3["fl.controls.Button"];
        assert_eq!(button.minimum_player_version, "9");
        assert!(
            button
                .parameters
                .iter()
                .any(|p| p.id == "label" && p.default_value == "Label")
        );
        let as2 = load_as2_definitions().expect("AS2 definitions parse");
        assert!(!as2.is_empty());
        let as1 = load_as1_definitions().expect("AS1 definitions parse");
        assert!(as1.values().any(|d: &ComponentDefinition| d.legacy));
        let f5 = load_f5_definitions().expect("F5 definitions parse");
        assert!(f5.values().any(|d| d.smart_clip));
        let swc = parse_swc_declarations(AS2_SWC_DEFINITIONS_XML).expect("SWC parses");
        assert!(swc.contains_key("Accordion"), "{swc:?}");
    }
}
