// SPDX-License-Identifier: LGPL-3.0-or-later
//! Component payload attachment and library
//! naming (Java `ComponentConverter` /
//! `As2ComponentConverter` convert-time steps).
//! Live-preview `.swf` generation is a deferred
//! seam (preview attrs omitted).

use std::collections::{BTreeMap, HashMap};

use flex_xfl::{Frame, Layer, RawAttrs, SymbolItem, SymbolType, Timeline, TimelineElement};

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
        // Worker-sentinel mode (parallel symbol conversion):
        // emit a per-symbol sentinel uniqueID; the merge
        // assigns real numbers in character order.
        let unique_id = if let Some(seq) = &mut converter.uid_sentinel {
            let n = *seq;
            *seq += 1;
            format!("uidWS{n}")
        } else {
            converter.component_instance_counter =
                converter.component_instance_counter.saturating_add(1);
            converter.component_instance_counter.to_string()
        };
        raw_attrs.insert("componentInstance".to_string(), "true".to_string());
        raw_attrs.insert("uniqueID".to_string(), unique_id);
        raw_attrs.insert(
            "parametersAsXML".to_string(),
            crate::flash::xfl::component_converter::parameter_xml(
                definition,
                &std::collections::BTreeMap::new(),
            ),
        );
    }
}

type InitializerChanges = BTreeMap<i32, crate::flash::xfl::initializer_analysis::Initializer>;

fn is_component_instance(el: &TimelineElement) -> bool {
    el.raw_attrs
        .get("componentInstance")
        .is_some_and(|v| v == "true")
}

fn collect_instance_names(el: &TimelineElement, out: &mut Vec<String>) {
    if is_component_instance(el)
        && let Some(name) = &el.name
    {
        out.push(name.clone());
    }
    for m in &el.members {
        collect_instance_names(m, out);
    }
}

/// Split held frames at initializer-change points
/// (Java split pass, ComponentConverter.java:713-738):
/// the frame record is cloned per segment with
/// adjusted index/duration.
fn split_layer_frames(layer: &mut Layer, by_instance: &HashMap<String, InitializerChanges>) {
    let mut out: Vec<Frame> = Vec::with_capacity(layer.frames.len());
    for frame in layer.frames.drain(..) {
        let start = i32::try_from(frame.index).unwrap_or(i32::MAX);
        let end = start.saturating_add(i32::try_from(frame.duration).unwrap_or(i32::MAX));
        let mut names = Vec::new();
        for el in &frame.elements {
            collect_instance_names(el, &mut names);
        }
        let mut points: Vec<i32> = Vec::new();
        for name in &names {
            if let Some(changes) = by_instance.get(name) {
                points.extend(changes.keys().filter(|&&f| f > start && f < end));
            }
        }
        points.sort_unstable();
        points.dedup();
        if points.is_empty() {
            out.push(frame);
            continue;
        }
        let mut cur = frame;
        let mut seg_start = start;
        for p in points {
            let mut seg = cur.clone();
            seg.duration = u32::try_from(p - seg_start).unwrap_or(0);
            out.push(seg);
            cur.index = usize::try_from(p).unwrap_or(usize::MAX);
            seg_start = p;
        }
        cur.duration = u32::try_from(end - seg_start).unwrap_or(0);
        out.push(cur);
    }
    layer.frames = out;
    for child in &mut layer.children {
        split_layer_frames(child, by_instance);
    }
}

fn apply_values(
    el: &mut TimelineElement,
    frame_index: usize,
    by_instance: &HashMap<String, InitializerChanges>,
    converter: &Converter<'_>,
    name_to_id: &HashMap<&str, i32>,
    counter: &mut u32,
) {
    if is_component_instance(el) {
        *counter = counter.saturating_add(1);
        el.raw_attrs
            .insert("uniqueID".to_string(), counter.to_string());
        let frame_i = i32::try_from(frame_index).unwrap_or(i32::MAX);
        let values = el
            .name
            .as_deref()
            .and_then(|name| by_instance.get(name))
            .and_then(|changes| {
                changes
                    .range(..=frame_i)
                    .next_back()
                    .map(|(_, init)| init.values.clone())
            });
        if let Some(values) = values
            && let Some(definition) = el
                .library_item_ref
                .as_deref()
                .and_then(|r| name_to_id.get(r))
                .and_then(|id| converter.components.definition(*id))
        {
            let values: BTreeMap<String, String> = values.into_iter().collect();
            el.raw_attrs.insert(
                "parametersAsXML".to_string(),
                crate::flash::xfl::component_converter::parameter_xml(definition, &values),
            );
        }
    }
    for m in &mut el.members {
        apply_values(m, frame_index, by_instance, converter, name_to_id, counter);
    }
}

fn apply_layer(
    layer: &mut Layer,
    by_instance: &HashMap<String, InitializerChanges>,
    converter: &Converter<'_>,
    name_to_id: &HashMap<&str, i32>,
    counter: &mut u32,
) {
    split_layer_frames(layer, by_instance);
    for frame in &mut layer.frames {
        for el in &mut frame.elements {
            apply_values(el, frame.index, by_instance, converter, name_to_id, counter);
        }
    }
    for child in &mut layer.children {
        apply_layer(child, by_instance, converter, name_to_id, counter);
    }
}

fn apply_to_timeline(
    tl: &mut Timeline,
    owner: &str,
    converter: &Converter<'_>,
    name_to_id: &HashMap<&str, i32>,
    counter: &mut u32,
) {
    let Some(analysis) = &converter.initializer_analysis else {
        return;
    };
    let Some(by_instance) = analysis.initializers.get(owner) else {
        return;
    };
    for layer in &mut tl.layers {
        apply_layer(layer, by_instance, converter, name_to_id, counter);
    }
}

/// Initializer parameter application (Java
/// `convertInstances`, ComponentConverter.java:698-760):
/// split held frames at change points, render
/// per-segment `parametersAsXML` from the floored
/// initializer (merged over definition defaults),
/// and renumber `uniqueID`s per file in document
/// order. Files whose owner has no recorded
/// initializers keep conversion-time defaults and
/// numbering (renumber scoped to applied files).
pub(super) fn apply_initializer_parameters(
    converter: &Converter<'_>,
    timelines: &mut [Timeline],
    symbols: &mut [(String, SymbolItem)],
    document_class: Option<&str>,
) {
    let Some(analysis) = &converter.initializer_analysis else {
        return;
    };
    if analysis.initializers.is_empty() {
        return;
    }
    let name_to_id: HashMap<&str, i32> = converter
        .names
        .iter()
        .map(|(id, name)| (name.as_str(), *id))
        .collect();
    {
        let mut counter = 0u32;
        let owner = document_class.unwrap_or_default();
        for tl in timelines.iter_mut() {
            apply_to_timeline(tl, owner, converter, &name_to_id, &mut counter);
        }
    }
    for (_, symbol) in symbols.iter_mut() {
        let Some(tl) = &mut symbol.timeline else {
            continue;
        };
        let owner = symbol
            .raw_attrs
            .get("linkageClassName")
            .or_else(|| symbol.raw_attrs.get("actionscriptClass"))
            .cloned()
            .unwrap_or_default();
        let mut counter = 0u32;
        apply_to_timeline(tl, &owner, converter, &name_to_id, &mut counter);
    }
}
