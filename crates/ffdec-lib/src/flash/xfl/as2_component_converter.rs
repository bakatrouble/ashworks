// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2/AS1 component matching (Java
//! `As2ComponentConverter` ctor, lines
//! 109-242 subset), ported onto resolved tags.
//!
//! Consumption seams (FLEX-219):
//! - `hasRegistration` gates compiled/legacy
//!   matching via the landed `as2_registration`
//!   scan, and `analyze` runs over the selected
//!   set (its false result clears components,
//!   Java ctor tail). Legacy/bundled deep walks
//!   (`getNeededCharactersDeep`) are not ported:
//!   those sets stay empty here.
//! - Clip-action initializer *consumption* into
//!   instance parameters is keyed by
//!   (owner, tag index, record index) in the
//!   registration analysis; timeline conversion
//!   does not retain source tag indices per
//!   placement, so matched instances keep
//!   definition-default parameters and clip
//!   actions stay ordinary symbol scripts
//!   (recorded blocker, timeline-builder seam).
//!
//! Smart Clip matching via `SmartClipRuntime`
//! signatures and non-compiled export-name
//! matching are ported.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::component_definition::{
    AS1_COMPONENT_DEFINITIONS_XML, AS2_COMPONENT_DEFINITIONS_XML, AS2_SWC_DEFINITIONS_XML,
    ComponentDefinition, SwcDeclaration, load_as1_definitions, load_as2_definitions,
    load_f5_definitions, parse_swc_declarations,
};
use crate::flash::xfl::smart_clip_runtime::SmartClipRuntime;

/// AS2 component match state (Java
/// `As2ComponentConverter` fields subset).
#[derive(Debug, Clone, Default)]
pub struct As2State {
    /// Character id -> definition name.
    pub components: BTreeMap<i32, String>,
    /// Definitions by name.
    pub definitions: BTreeMap<String, ComponentDefinition>,
    /// SWC declarations by name.
    pub declarations: BTreeMap<String, SwcDeclaration>,
    /// Class-properties text by definition name.
    pub class_properties: BTreeMap<String, String>,
    /// AS2 asset export-name -> path.
    pub asset_names: BTreeMap<String, String>,
    /// MX (AS1) asset export-name -> path.
    pub legacy_asset_names: BTreeMap<String, String>,
    /// Bundled dependency character ids.
    pub bundled: HashSet<i32>,
    /// Legacy asset character ids.
    pub legacy_assets: HashSet<i32>,
    /// Registration analysis outcome (Java
    /// `initializers` after the ctor-tail gate;
    /// empty when analysis declined).
    pub registration: crate::flash::xfl::as2_registration::As2RegistrationAnalysis,
}

impl As2State {
    /// Collect matched AS2 components.
    #[must_use]
    pub fn collect(swf: &Swf) -> Self {
        let mut state = Self {
            declarations: parse_swc_declarations(AS2_SWC_DEFINITIONS_XML).unwrap_or_default(),
            ..Self::default()
        };
        parse_as2_metadata(&mut state);
        let mut definitions: Vec<ComponentDefinition> = Vec::new();
        for map in [
            load_as2_definitions(),
            load_as1_definitions(),
            load_f5_definitions(),
        ]
        .into_iter()
        .flatten()
        {
            definitions.extend(map.into_values());
        }
        let smart_clips = SmartClipRuntime::new(swf);
        for definition in definitions {
            if definition.smart_clip {
                if definition.runtime_signature.is_empty() {
                    continue;
                }
                for character_id in swf.character_ids() {
                    let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(character_id)
                    else {
                        continue;
                    };
                    if smart_clips.signature(sprite) == definition.runtime_signature {
                        state
                            .definitions
                            .insert(definition.name.clone(), definition.clone());
                        state
                            .components
                            .insert(character_id, definition.name.clone());
                        break;
                    }
                }
                continue;
            }
            let Some(&character_id) = swf.export_name_to_character.get(&definition.export_name)
            else {
                continue;
            };
            let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(character_id) else {
                continue;
            };
            // Java ctor gates (:176-184): compiled needs
            // the `__Packages.<class>` character plus a
            // registration; legacy needs a registration;
            // non-compiled needs at least 2 sprite tags.
            if definition.compiled {
                let packages_name = format!("__Packages.{}", definition.class_name);
                if !swf.export_name_to_character.contains_key(&packages_name)
                    || !crate::flash::xfl::as2_registration::registration::has_registration(
                        swf,
                        character_id,
                        &definition,
                    )
                {
                    continue;
                }
            } else if definition.legacy {
                if !crate::flash::xfl::as2_registration::registration::has_registration(
                    swf,
                    character_id,
                    &definition,
                ) {
                    continue;
                }
            } else if sprite.sub_tags.len() < 2 {
                continue;
            }
            let dependencies_present = definition.required_classes.split(',').all(|dependency| {
                dependency.is_empty() || swf.export_name_to_character.contains_key(dependency)
            });
            if dependencies_present {
                state
                    .definitions
                    .insert(definition.name.clone(), definition.clone());
                state
                    .components
                    .insert(character_id, definition.name.clone());
            }
        }
        state.apply_registration_tail(swf);
        state
    }

    /// Ctor tail (Java :235 `analyze(swf)` gate): run
    /// registration analysis over the selected set; a
    /// false result clears components (initializers and
    /// bundled likewise discarded; legacy registrations
    /// stay, as in Java).
    fn apply_registration_tail(&mut self, swf: &Swf) {
        if self.components.is_empty() {
            return;
        }
        let components: HashMap<i32, std::sync::Arc<ComponentDefinition>> = self
            .components
            .iter()
            .filter_map(|(id, name)| {
                self.definitions
                    .get(name)
                    .map(|def| (*id, std::sync::Arc::new(def.clone())))
            })
            .collect();
        let mut analysis = crate::flash::xfl::as2_registration::As2RegistrationAnalysis::new(
            components,
            HashSet::new(),
            HashSet::new(),
        );
        if analysis.analyze(swf) {
            self.registration = analysis;
        } else {
            self.components.clear();
        }
    }

    /// Whether a character is a matched AS2 component.
    #[must_use]
    pub fn is_component(&self, character_id: i32) -> bool {
        self.components.contains_key(&character_id)
    }

    /// Definition for a matched character.
    #[must_use]
    pub fn definition(&self, character_id: i32) -> Option<&ComponentDefinition> {
        self.components
            .get(&character_id)
            .and_then(|name| self.definitions.get(name))
    }

    /// Class-properties text for a definition name.
    #[must_use]
    pub fn class_properties_xml(&self, definition_name: &str) -> Option<&str> {
        self.class_properties
            .get(definition_name)
            .map(String::as_str)
    }
}

fn parse_as2_metadata(state: &mut As2State) {
    if let Ok(document) = roxmltree::Document::parse(AS2_COMPONENT_DEFINITIONS_XML) {
        for component in document
            .root()
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "component")
        {
            let name = component
                .attributes()
                .find(|a| a.name() == "name")
                .map(|a| a.value().to_string());
            let properties: Vec<String> = component
                .descendants()
                .filter(|n| n.is_element() && n.tag_name().name() == "classProperties")
                .map(|n| n.text().unwrap_or("").to_string())
                .collect();
            if properties.len() == 1
                && let Some(name) = name
            {
                state.class_properties.insert(name, properties[0].clone());
            }
        }
        for asset in document
            .root()
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "asset")
        {
            let attr = |node: roxmltree::Node, key: &str| {
                node.attributes()
                    .find(|a| a.name() == key)
                    .map(|a| a.value().to_string())
            };
            if let (Some(export_name), Some(path)) =
                (attr(asset, "exportName"), attr(asset, "path"))
            {
                state.asset_names.insert(export_name, path);
            }
        }
    }
    if let Ok(document) = roxmltree::Document::parse(AS1_COMPONENT_DEFINITIONS_XML) {
        for asset in document
            .root()
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "asset")
        {
            let attr = |node: roxmltree::Node, key: &str| {
                node.attributes()
                    .find(|a| a.name() == key)
                    .map(|a| a.value().to_string())
            };
            if let (Some(export_name), Some(path)) =
                (attr(asset, "exportName"), attr(asset, "path"))
            {
                state.legacy_asset_names.insert(export_name, path);
            }
        }
    }
}

impl As2State {
    /// AS2 library naming (Java
    /// `initializeLibraryNames`, lines 504-543
    /// subset): component names first, then
    /// editable-asset paths. Bundled-character
    /// removal is a no-op in this slice (bundled
    /// is empty until registration matching lands).
    #[must_use]
    pub fn initialize_names(
        &self,
        swf: &Swf,
        names: &mut std::collections::BTreeMap<i32, String>,
    ) -> std::collections::HashSet<String> {
        let mut used: HashSet<String> = HashSet::new();
        for (id, def_name) in &self.components {
            let Some(definition) = self.definitions.get(def_name) else {
                continue;
            };
            let mut stem = definition.name.clone();
            if used.contains(&stem.to_lowercase()) && definition.legacy {
                stem = format!("{stem} v1");
            }
            let name = unique_name_as2(&stem, &mut used);
            names.insert(*id, name);
        }
        // Editable assets: legacy assets plus deep
        // dependencies of non-compiled components.
        let mut editable: HashSet<i32> = self.legacy_assets.clone();
        for (id, def_name) in &self.components {
            let Some(definition) = self.definitions.get(def_name) else {
                continue;
            };
            if !definition.compiled
                && let Some(tag) = swf.get_character(*id)
            {
                collect_deep(swf, tag, &mut editable);
            }
        }
        let mut folders: HashSet<String> = HashSet::new();
        for character_id in swf.character_ids() {
            if self.components.contains_key(&character_id) || !editable.contains(&character_id) {
                continue;
            }
            let export_name = swf
                .export_name_to_character
                .iter()
                .find(|(_, id)| **id == character_id)
                .map(|(name, _)| name.clone());
            let stem = match &export_name {
                Some(export)
                    if self.legacy_assets.contains(&character_id)
                        && let Some(path) = self.legacy_asset_names.get(export) =>
                {
                    path.clone()
                }
                Some(export) => self
                    .asset_names
                    .get(export)
                    .cloned()
                    .unwrap_or_else(|| format!("Component Assets/{export}")),
                None => format!("Component Assets/Symbol {character_id}"),
            };
            let name = unique_name_as2(&stem, &mut used);
            for parent in parent_folders(&name) {
                folders.insert(parent);
            }
            names.insert(character_id, name);
        }
        folders
    }
}

fn unique_name_as2(desired: &str, used: &mut HashSet<String>) -> String {
    let mut name = desired.to_string();
    let mut suffix = 2_i32;
    while !used.insert(name.to_lowercase()) {
        name = format!("{desired} {suffix}");
        suffix += 1;
    }
    name
}

fn parent_folders(name: &str) -> Vec<String> {
    let mut folders = Vec::new();
    let mut slash = name.rfind('/');
    while let Some(pos) = slash {
        if pos == 0 {
            break;
        }
        folders.push(name[..pos].to_string());
        slash = name[..pos].rfind('/');
    }
    folders
}

fn collect_deep(swf: &Swf, tag: &ResolvedTag, out: &mut HashSet<i32>) {
    let mut queue = vec![tag];
    let mut seen: HashSet<i32> = HashSet::new();
    while let Some(current) = queue.pop() {
        for needed in crate::flash::xfl::component_library::needed_ids(swf, current) {
            if !seen.insert(needed) {
                continue;
            }
            out.insert(needed);
            if let Some(child) = swf.get_character(needed) {
                queue.push(child);
            }
        }
    }
}
