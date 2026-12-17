// SPDX-License-Identifier: LGPL-3.0-or-later
//! Component payload attachment and library
//! naming (Java `ComponentConverter` /
//! `As2ComponentConverter` convert-time steps).
//! Live-preview `.swf` generation is a deferred
//! seam (preview attrs omitted).

use flex_xfl::{RawAttrs, SymbolItem, SymbolType};

use crate::flash::swf::Swf;

use super::context::Converter;

/// Attach component payload to a sprite symbol
/// (Java `ComponentConverter.convert` AS3/AS2
/// DOMComponentItem rewrite).
pub(super) fn attach_component_payload(
    converter: &mut Converter<'_>,
    symbol: &mut SymbolItem,
    character_id: i32,
) {
    // Component payload (Java
    // ComponentConverter.convert DOMComponentItem
    // rewrite; live-preview .swf generation is a
    // deferred seam — preview attrs omitted).
    if converter.is_as3 {
        if let Some(definition) = converter.components.definition(character_id).cloned() {
            symbol.symbol_type = SymbolType::Component;
            symbol.raw_attrs.insert(
                "actionscriptClass".to_string(),
                definition.class_name.clone(),
            );
            symbol
                .raw_attrs
                .insert("tooltip".to_string(), definition.name.clone());
            symbol
                .raw_attrs
                .insert("parametersAreLocked".to_string(), "true".to_string());
            symbol
                .raw_attrs
                .insert("requiredMinimumASVersion".to_string(), "3".to_string());
            symbol.raw_attrs.insert(
                "requiredMinimumPlayerVersion".to_string(),
                definition.minimum_player_version.clone(),
            );
            crate::flash::xfl::component_converter::attach_payload(symbol, &definition);
            crate::flash::xfl::component_converter::append_icon(
                symbol,
                &definition,
                &mut converter.dat_files,
            );
        }
    } else if let Some(definition) = converter.as2_components.definition(character_id).cloned() {
        symbol.symbol_type = SymbolType::Component;
        crate::flash::xfl::component_converter::attach_payload(symbol, &definition);
        if let Some(class_properties) = converter
            .as2_components
            .class_properties_xml(&definition.name)
        {
            symbol.class_properties_xml = Some(class_properties.to_string());
        }
        crate::flash::xfl::component_converter::append_icon(
            symbol,
            &definition,
            &mut converter.dat_files,
        );
    }
}

/// Component library naming before grouping
/// (Java `initializeLibraryNames`; the port
/// initializes base names in `Converter::new`, so
/// component roots overwrite with the same final
/// paths modulo collision suffixes).
pub(super) fn apply_component_names(converter: &mut Converter<'_>, swf: &Swf) {
    // Component library naming (Java
    // `initializeLibraryNames` before
    // CharacterLibraryNames.initialize; the port
    // initializes base names in Converter::new, so
    // component roots overwrite with the same
    // final paths modulo collision suffixes).
    if converter.is_as3 && !converter.components.components.is_empty() {
        let defs: std::collections::BTreeMap<
            i32,
            crate::flash::xfl::component_definition::ComponentDefinition,
        > = converter
            .components
            .components
            .iter()
            .filter_map(|(id, class)| {
                converter
                    .components
                    .definitions
                    .get(class)
                    .map(|def| (*id, def.clone()))
            })
            .collect();
        let chars: std::collections::HashSet<i32> = converter.character_ids().into_iter().collect();
        let classes: std::collections::HashSet<String> =
            converter.components.definitions.keys().cloned().collect();
        let folders = crate::flash::xfl::component_library::ComponentLibrary::new()
            .initialize_names(swf, &chars, &defs, &classes, &mut converter.names);
        for folder in folders {
            converter.folders.insert(folder);
        }
    } else if !converter.is_as3 && !converter.as2_components.components.is_empty() {
        let folders = converter
            .as2_components
            .initialize_names(swf, &mut converter.names);
        for folder in folders {
            converter.folders.insert(folder);
        }
    }
}

/// Component-instance marker (Java
/// `convertInstances` DOMComponentInstance
/// rename; initializer values are the deferred
/// AVM2/action analysis seam, so definition
/// defaults render here).
pub(super) fn mark_component_instance(
    converter: &mut Converter<'_>,
    character_id: i32,
    raw_attrs: &mut RawAttrs,
) {
    let component_definition = if converter.is_as3 {
        converter.components.definition(character_id).cloned()
    } else {
        converter.as2_components.definition(character_id).cloned()
    };
    if let Some(definition) = &component_definition {
        converter.component_instance_counter =
            converter.component_instance_counter.saturating_add(1);
        let unique_id = converter.component_instance_counter;
        raw_attrs.insert("componentInstance".to_string(), "true".to_string());
        raw_attrs.insert("uniqueID".to_string(), unique_id.to_string());
        raw_attrs.insert(
            "parametersAsXML".to_string(),
            crate::flash::xfl::component_converter::parameter_xml(
                definition,
                &std::collections::BTreeMap::new(),
            ),
        );
    }
}
