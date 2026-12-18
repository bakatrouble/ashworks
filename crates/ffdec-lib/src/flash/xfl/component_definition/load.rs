// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF-filtered definition loading graft (lane=main
//! 6e-87 semantics on the XFL lane's type shapes):
//! `ComponentParameter::attribute`,
//! `ComponentDefinition::parameter`, and the
//! `variantClass`-filtered `load` / `load_default`
//! (Java `ComponentDefinition.load(swf, resource)`,
//! `ComponentDefinition.java:140-166`).
//!
//! Split out of `mod.rs` for the <400-line layout
//! gate (master's file is 340 lines; see census).

use crate::flash::swf::Swf;

use super::{
    AS1_COMPONENT_DEFINITIONS_XML, AS2_COMPONENT_DEFINITIONS_XML, COMPONENT_DEFINITIONS_XML,
    ComponentDefinition, ComponentParameter, F5_SMARTCLIP_DEFINITIONS_XML,
};

/// Schema-load failure (FLEX-240; Java throws
/// `IOException` for a missing resource).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ComponentDefinitionError {
    /// Unknown bundled resource name.
    #[error("Missing standard component schemas")]
    UnknownResource,
    /// Bundled XML failed to parse.
    #[error("bundled component schemas parse: {message}")]
    BundledParse {
        /// Parser error text.
        message: String,
    },
}

impl ComponentParameter {
    /// Attribute value by name (Java
    /// `attributes.get(name)`).
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }
}

impl ComponentDefinition {
    /// Parameter by id (Java `parameters.get(id)`).
    #[must_use]
    pub fn parameter(&self, id: &str) -> Option<&ComponentParameter> {
        self.parameters.iter().find(|parameter| parameter.id == id)
    }

    /// Loads the default AS3 schemas (Java
    /// `load(swf)` over `component_definitions.xml`).
    /// The resource is a bundled constant, so a load
    /// failure (unreachable in practice) yields no
    /// definitions instead of panicking (FLEX-240).
    #[must_use]
    pub fn load_default(swf: &Swf) -> Vec<ComponentDefinition> {
        Self::load(swf, "component_definitions.xml").unwrap_or_default()
    }

    /// Loads schemas from a bundled resource (Java
    /// `load(swf, resource)`): components whose
    /// `variantClass` has no script pack in `swf`
    /// are skipped; later duplicates replace earlier
    /// ones in place (LinkedHashMap `put`).
    ///
    /// # Errors
    /// [`ComponentDefinitionError::UnknownResource`]
    /// for an unknown resource name (Java throws
    /// `IOException`), or the bundled-parse failure.
    pub fn load(
        swf: &Swf,
        resource: &str,
    ) -> Result<Vec<ComponentDefinition>, ComponentDefinitionError> {
        let xml = match resource {
            "component_definitions.xml" => COMPONENT_DEFINITIONS_XML,
            "as1_component_definitions.xml" => AS1_COMPONENT_DEFINITIONS_XML,
            "as2_component_definitions.xml" => AS2_COMPONENT_DEFINITIONS_XML,
            "f5_smartclip_definitions.xml" => F5_SMARTCLIP_DEFINITIONS_XML,
            _ => return Err(ComponentDefinitionError::UnknownResource),
        };
        let document = roxmltree::Document::parse(xml).map_err(|e| {
            ComponentDefinitionError::BundledParse {
                message: e.to_string(),
            }
        })?;
        let root = document.root_element();
        let mut definitions: Vec<ComponentDefinition> = Vec::new();
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.tag_name().name() != "component" {
                continue;
            }
            let definition = super::parse_definition(child);
            if !definition.variant_class.is_empty()
                && swf
                    .get_script_packs_by_class_names(&[&definition.variant_class])
                    .is_empty()
            {
                continue;
            }
            if let Some(existing) = definitions
                .iter_mut()
                .find(|entry| entry.class_name == definition.class_name)
            {
                *existing = definition;
            } else {
                definitions.push(definition);
            }
        }
        Ok(definitions)
    }
}
