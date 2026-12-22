// SPDX-License-Identifier: LGPL-3.0-or-later
//! Heuristic identifier hints (layer 2,
//! port extension beyond Java): readable
//! replacement candidates for invalid identifiers
//! from SWF evidence. Java has no equivalent
//! (`RenameType` offers only `TYPENUMBER` /
//! `RANDOMWORD`, `flash/abc/RenameType.java:19-28`);
//! hints feed the same one-map pass in
//! `super::swf_rename`, so references still
//! change together and collisions fall back to
//! the numbered generator.
//!
//! Rules, first hit per original wins: (1)
//! superclass/interface name for an invalid class
//! (`Sprite` -> deduplicated `Sprite_N` by the
//! caller); (2) `[Embed(source=...)]` stem;
//! (3) same-disp trait partner (getter/setter);
//! (4) slot/const field type, decapitalized
//! (`TextField` -> `textField`); param_names are
//! not renamed (Java parity);
//! (5) `addEventListener` handler -> `on<Event>`;
//! (6) SymbolClass linkage name by character id;
//! (7) sanitized original. Tagged-order
//! collection makes runs deterministic.

use std::collections::{HashMap, HashSet};

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

use crate::flash::helpers::utf8_helper::utf8_decode;
use crate::flash::swf::Swf;
use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::heuristic_traits::{event_hints, walk_traits};
use super::swf_rename::{is_valid_avm2_name, is_valid_ns_part_text};

/// Pool string at `index`.
pub(super) fn string_at(abc: &Abc, index: u32) -> String {
    if index == 0 {
        return String::new();
    }
    abc.pool
        .strings
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .map_or_else(String::new, |bytes| utf8_decode(bytes))
}

/// Multiname name text at `index`.
pub(super) fn multiname_name_text(abc: &Abc, index: u32) -> String {
    let name_index = match abc
        .pool
        .multinames
        .get(usize::try_from(index).unwrap_or(usize::MAX))
    {
        Some(
            Multiname::QName { name, .. }
            | Multiname::QNameA { name, .. }
            | Multiname::RTQName { name }
            | Multiname::RTQNameA { name }
            | Multiname::Multiname { name, .. }
            | Multiname::MultinameA { name, .. }
            | Multiname::TypeName { name, .. },
        ) => *name,
        _ => 0,
    };
    string_at(abc, name_index)
}

/// Inserts a valid candidate for an invalid
/// original (first hint wins).
pub(super) fn hint(hints: &mut HashMap<String, String>, original: &str, candidate: &str) {
    if original.is_empty()
        || !is_valid_avm2_name(candidate)
        || candidate == original
        || hints.contains_key(original)
    {
        return;
    }
    hints.insert(original.to_string(), candidate.to_string());
}

/// Sanitized original: invalid chars -> `_`,
/// leading digits dropped; only when valid.
pub(super) fn sanitized(text: &str) -> Option<String> {
    let mapped: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = mapped.trim_start_matches(|c: char| c.is_ascii_digit());
    if is_valid_avm2_name(trimmed) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Character-id -> simple symbol class name.
fn symbol_names_by_character(tags: &[ResolvedTag], out: &mut HashMap<i32, String>) {
    for tag in tags {
        match tag {
            ResolvedTag::SymbolClass(symbol) => {
                for (name, id) in symbol.names.iter().zip(&symbol.tags) {
                    let simple = name.rsplit('.').next().unwrap_or(name);
                    out.entry(*id).or_insert_with(|| simple.to_string());
                }
            }
            ResolvedTag::ExportAssets(export) => {
                for (name, id) in export.names.iter().zip(&export.tags) {
                    let simple = name.rsplit('.').next().unwrap_or(name);
                    out.entry(*id).or_insert_with(|| simple.to_string());
                }
            }
            ResolvedTag::DefineSprite(sprite) => {
                symbol_names_by_character(&sprite.sub_tags, out);
            }
            _ => {}
        }
    }
}

/// Place class names linked by character id (6).
fn place_hints(
    tags: &[ResolvedTag],
    symbols: &HashMap<i32, String>,
    hints: &mut HashMap<String, String>,
) {
    fn one<T: PlaceObjectTypeTag>(
        place: &T,
        symbols: &HashMap<i32, String>,
        hints: &mut HashMap<String, String>,
    ) {
        let Some(class_name) = place.get_class_name() else {
            return;
        };
        let simple = class_name.rsplit('.').next().unwrap_or(class_name);
        if is_valid_avm2_name(simple) {
            return;
        }
        if let Some(linked) = symbols.get(&place.get_character_id()) {
            hint(hints, simple, linked);
        }
    }
    for tag in tags {
        match tag {
            ResolvedTag::DefineSprite(sprite) => {
                place_hints(&sprite.sub_tags, symbols, hints);
            }
            ResolvedTag::PlaceObject(place) => one(place, symbols, hints),
            ResolvedTag::PlaceObject2(place) => one(place, symbols, hints),
            ResolvedTag::PlaceObject3(place) => one(place, symbols, hints),
            ResolvedTag::PlaceObject4(place) => one(place, symbols, hints),
            _ => {}
        }
    }
}

/// Per-ABC hints (rules 1, 4-params, 5, 7; trait
/// rules live in `super::heuristic_traits`).
fn abc_hints(abc: &Abc, hints: &mut HashMap<String, String>) {
    class_name_hints(abc, hints);
    trait_hints(abc, hints);
    for body in &abc.bodies {
        event_hints(abc, body, hints);
    }
    string_hints(abc, hints);
    namespace_hints(abc, hints);
}

/// Rule 1/5 class-name hints over instances.
fn class_name_hints(abc: &Abc, hints: &mut HashMap<String, String>) {
    for instance in &abc.instances {
        let name = multiname_name_text(abc, instance.name);
        if is_valid_avm2_name(&name) {
            continue;
        }
        let super_name = multiname_name_text(abc, instance.super_name);
        if super_name != "Object" && is_valid_avm2_name(&super_name) {
            hint(hints, &name, &super_name);
            continue;
        }
        for &iface in &instance.interfaces {
            let iface_name = multiname_name_text(abc, iface);
            if is_valid_avm2_name(&iface_name) {
                hint(hints, &name, &iface_name);
                break;
            }
        }
    }
}

/// Trait hints over scripts, instances, and classes.
fn trait_hints(abc: &Abc, hints: &mut HashMap<String, String>) {
    let mut visited_classes = HashSet::new();
    let mut visited_bodies = HashSet::new();
    for script in &abc.scripts {
        walk_traits(
            abc,
            &script.traits,
            hints,
            &mut visited_classes,
            &mut visited_bodies,
        );
    }
    for instance in &abc.instances {
        walk_traits(
            abc,
            &instance.traits,
            hints,
            &mut visited_classes,
            &mut visited_bodies,
        );
    }
    for class in &abc.classes {
        walk_traits(
            abc,
            &class.traits,
            hints,
            &mut visited_classes,
            &mut visited_bodies,
        );
    }
}

/// Rule 7 string-pool hints.
fn string_hints(abc: &Abc, hints: &mut HashMap<String, String>) {
    for bytes in abc.pool.strings.iter().skip(1) {
        let text = utf8_decode(bytes);
        if !is_valid_avm2_name(&text)
            && let Some(candidate) = sanitized(&text)
        {
            hint(hints, &text, &candidate);
        }
    }
}

/// Namespace-part hints.
fn namespace_hints(abc: &Abc, hints: &mut HashMap<String, String>) {
    for &(kind, name_index) in abc.pool.namespaces.iter().skip(1) {
        if kind != 22 {
            continue;
        }
        let package = string_at(abc, name_index);
        for part in package.split('.') {
            if !is_valid_ns_part_text(part)
                && let Some(candidate) = sanitized(part)
            {
                hint(hints, part, &candidate);
            }
        }
    }
}
/// Collects heuristic hints for the whole SWF.
#[must_use]
pub fn collect_hints(swf: &Swf) -> HashMap<String, String> {
    let mut hints: HashMap<String, String> = HashMap::new();
    for tag in &swf.tags {
        let abc = match tag {
            ResolvedTag::DoAbc(tag) => tag.abc.as_ref(),
            ResolvedTag::DoAbc2(tag) => tag.abc.as_ref(),
            _ => None,
        };
        if let Some(abc) = abc {
            abc_hints(abc, &mut hints);
        }
    }
    let mut symbols: HashMap<i32, String> = HashMap::new();
    symbol_names_by_character(&swf.tags, &mut symbols);
    place_hints(&swf.tags, &symbols, &mut hints);
    hints
}
