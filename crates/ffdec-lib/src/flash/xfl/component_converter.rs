// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 component definition matching and
//! parameter payload generation (Java
//! `ComponentConverter` ctor matching lines
//! 151-163, `parameterXml` lines 662-675,
//! `appendIcon` lines 229-262, `scalarValue`
//! lines 396-425), ported onto resolved tags
//! and the shared flex-xfl model.
//!
//! Deferred seam (documented): initializer
//! analysis (`analyze`/`readInitializer`,
//! AVM2 graph conversion over script packs)
//! belongs to indexing/the main converter — initial
//! parameter values therefore always render
//! definition defaults, and no component is
//! blocked by initializer analysis here.

use std::collections::BTreeMap;

use ash_xfl::{ComponentParam, RawAttrs, SymbolItem};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::as2_component_converter::As2State;
use crate::flash::xfl::component_definition::ComponentParameter;
use crate::flash::xfl::component_definition::{ComponentDefinition, load_as3_definitions};
use crate::flash::xfl::component_icons::icon_bytes;
use crate::flash::xfl::initializer_analysis::InitializerAnalysis;

/// Matched AS3 components (Java
/// `definitions` + `components` maps).
#[derive(Debug, Clone, Default)]
pub struct ComponentState {
    /// Definitions by class name.
    pub definitions: BTreeMap<String, ComponentDefinition>,
    /// Character id -> class name.
    pub components: BTreeMap<i32, String>,
}

impl ComponentState {
    /// Match AS3 definitions against sprite
    /// characters by class with required
    /// classes present (Java ctor lines
    /// 151-163; initializer analysis deferred).
    #[must_use]
    pub fn collect(swf: &Swf) -> Self {
        let mut state = Self::default();
        let Ok(definitions) = load_as3_definitions() else {
            return state;
        };
        for definition in definitions.into_values() {
            let Some(character) = swf.get_character_by_class(&definition.class_name) else {
                continue;
            };
            if !matches!(character, ResolvedTag::DefineSprite(_)) {
                continue;
            }
            let dependencies_present = definition.required_classes.split(',').all(|dependency| {
                dependency.is_empty() || swf.get_character_by_class(dependency).is_some()
            });
            if dependencies_present {
                let Some(id) = super::converter::character::character_id(character) else {
                    continue;
                };
                state.components.insert(id, definition.class_name.clone());
                state
                    .definitions
                    .insert(definition.class_name.clone(), definition);
            }
        }
        state
    }

    /// Whether a character is a matched component.
    #[must_use]
    pub fn is_component(&self, character_id: i32) -> bool {
        self.components.contains_key(&character_id)
    }

    /// Definition for a matched character.
    #[must_use]
    pub fn definition(&self, character_id: i32) -> Option<&ComponentDefinition> {
        self.components
            .get(&character_id)
            .and_then(|class| self.definitions.get(class))
    }
}

/// Literal parameter value kinds (Java
/// `scalarValue` graph-item kinds).
#[derive(Debug, Clone, PartialEq)]
pub enum LiteralValue {
    /// Boolean literal.
    Bool(bool),
    /// String literal.
    Text(String),
    /// Number literal.
    Number(f64),
}

/// Scalar parameter serialization (Java
/// `scalarValue`, lines 396-425).
#[must_use]
pub fn scalar_value(parameter: &ComponentParameter, value: &LiteralValue) -> Option<String> {
    match parameter.parameter_type.as_str() {
        "Boolean" => match value {
            LiteralValue::Bool(b) => Some(b.to_string()),
            _ => None,
        },
        "String" | "Video Content Path" | "Video Skin" | "List" => {
            if parameter.parameter_type == "List"
                && let LiteralValue::Bool(b) = value
            {
                let text = b.to_string();
                let enumeration = parameter
                    .attributes
                    .get("enumeration")
                    .map_or("", String::as_str);
                return enumeration
                    .split(',')
                    .any(|entry| entry == text)
                    .then_some(text);
            }
            let LiteralValue::Text(text) = value else {
                return None;
            };
            match parameter.attributes.get("enumeration") {
                None => Some(text.clone()),
                Some(enumeration) => enumeration
                    .split(',')
                    .any(|entry| entry == text.as_str())
                    .then_some(text.clone()),
            }
        }
        "Number" => match value {
            LiteralValue::Number(n) if n.is_finite() => Some(fmt_number(*n)),
            _ => None,
        },
        "Color" => match value {
            LiteralValue::Number(n) if *n >= 0.0 && *n <= f64::from(0xFF_FFFF_u32) =>
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "range-checked color"
                )]
                Some(format!("#{:06X}", *n as u32))
            }
            _ => None,
        },
        _ => None,
    }
}

fn fmt_number(value: f64) -> String {
    if (value - value.trunc()).abs() < f64::EPSILON && value.abs() < 1e15 {
        #[expect(clippy::cast_possible_truncation, reason = "integral within 1e15")]
        {
            format!("{}", value as i64)
        }
    } else {
        format!("{value}")
    }
}

/// Parameter XML payload (Java
/// `parameterXml`): `<property>` entries with
/// `defaultValue` replaced by supplied values.
#[must_use]
pub fn parameter_xml(
    definition: &ComponentDefinition,
    values: &BTreeMap<String, String>,
) -> String {
    use ash_ast::xml::XmlNode;
    use ash_print::xml::{XmlPrintOptions, element, empty_element, print_nodes};
    let options = XmlPrintOptions::standalone();
    let mut nodes: Vec<XmlNode<String>> = Vec::new();
    for parameter in &definition.parameters {
        let mut attrs: Vec<(&str, &str)> = Vec::new();
        for (key, value) in &parameter.attributes {
            let resolved = if key == "defaultValue" {
                values
                    .get(&parameter.id)
                    .unwrap_or(&parameter.default_value)
            } else {
                value
            };
            attrs.push((key.as_str(), resolved.as_str()));
        }
        nodes.push(element(
            "property",
            &[("id", parameter.id.as_str())],
            vec![empty_element("Inspectable", &attrs, &options)],
            &options,
        ));
    }
    let rendered = print_nodes(&nodes, &|_: &String| ash_doc_ir::Doc::empty(), &options).render(
        &ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        },
    );
    format!("   {rendered}\n")
}

/// Typed component parameters for a definition
/// with values applied (flex-xfl model form of
/// `parameterXml`).
#[must_use]
pub fn component_params(
    definition: &ComponentDefinition,
    values: &BTreeMap<String, String>,
) -> Vec<ComponentParam> {
    definition
        .parameters
        .iter()
        .map(|parameter| {
            let mut inspectable: RawAttrs = parameter.attributes.clone();
            if let Some(value) = values.get(&parameter.id) {
                inspectable.insert("defaultValue".to_string(), value.clone());
            }
            ComponentParam {
                id: parameter.id.clone(),
                inspectable,
            }
        })
        .collect()
}

/// Attach the definition icon to a symbol
/// (Java `appendIcon`): sets `customIconID`
/// when present, registers the `.dat` payload,
/// and fills `custom_icon` attrs with `href`.
pub fn append_icon(
    symbol: &mut SymbolItem,
    definition: &ComponentDefinition,
    dat_files: &mut Vec<(String, Vec<u8>)>,
) {
    if !definition.icon_id.is_empty() {
        symbol
            .raw_attrs
            .insert("customIconID".to_string(), definition.icon_id.clone());
    }
    let Some(icon) = &definition.icon else {
        return;
    };
    let Some(bytes) = icon_bytes(&icon.resource) else {
        return;
    };
    let stem = format!(
        "component_{}_icon",
        definition
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
    );
    let mut filename = format!("{stem}.dat");
    let mut suffix = 2_i32;
    while dat_files.iter().any(|(name, _)| name == &filename) {
        filename = format!("{stem}_{suffix}.dat");
        suffix += 1;
    }
    dat_files.push((filename.clone(), bytes.to_vec()));
    let mut attrs: RawAttrs = icon.attributes.clone();
    attrs.insert("href".to_string(), filename);
    symbol.custom_icon = Some(attrs);
}

/// Attach definition payload (parameters) to a
/// component symbol with default values.
pub fn attach_payload(symbol: &mut SymbolItem, definition: &ComponentDefinition) {
    let empty = BTreeMap::new();
    symbol.component_params = component_params(definition, &empty);
    symbol.parameters_xml = Some(parameter_xml(definition, &empty));
}

/// Converter component collection (Java
/// `ComponentConverter`/`As2ComponentConverter`
/// construction in `convertSWF`).
impl super::converter::context::Converter<'_> {
    /// Collect matched components when script
    /// export is enabled.
    pub fn collect_components(&mut self) {
        if !self.settings.export_script {
            return;
        }
        if self.is_as3 {
            self.components = ComponentState::collect(self.swf);
            // Initializer analysis consumption (Java
            // `ComponentConverter` analyze tail): blocked
            // classes are removed from the preselected set
            // and per-instance initializer values are kept
            // for the payload post-pass. Skipped when no
            // component preselected (analysis would be
            // empty by construction).
            if !self.components.components.is_empty() {
                let packs = self.swf.get_as3_packs();
                let analysis = InitializerAnalysis::analyze_as3_components(
                    self.swf,
                    &packs,
                    self.settings.convert_deobfuscation_mode(),
                );
                self.components
                    .components
                    .retain(|_, class| !analysis.blocked_classes.contains(class));
                self.initializer_analysis = Some(std::sync::Arc::new(analysis));
            }
        } else {
            self.as2_components = As2State::collect(self.swf);
        }
    }
}
