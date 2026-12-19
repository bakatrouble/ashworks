// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait/body evidence for layer-2 hints
//! (FLEX-280): disp-id getter/setter pairing,
//! `[Embed]` stems, field types, and
//! `addEventListener` handler registration.
//! See `super::heuristic_names` for the rule list.

use std::collections::{HashMap, HashSet};

use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions::{
    CallPropVoid, CallProperty, GetLex, GetProperty, PushString,
};

use super::heuristic_names::{hint, multiname_name_text, sanitized, string_at};
use super::swf_rename::is_valid_avm2_name;

/// Trait tags (low nibble of `Trait.kind`).
pub(super) const TRAIT_SLOT: u8 = 0;
/// Method trait.
pub(super) const TRAIT_METHOD: u8 = 1;
/// Getter trait.
pub(super) const TRAIT_GETTER: u8 = 2;
/// Setter trait.
pub(super) const TRAIT_SETTER: u8 = 3;
/// Class trait.
pub(super) const TRAIT_CLASS: u8 = 4;
/// Function trait.
pub(super) const TRAIT_FUNCTION: u8 = 5;
/// Const trait.
pub(super) const TRAIT_CONST: u8 = 6;

/// Decapitalizes the first character.
pub(super) fn decapitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// `[Embed(source=...)]` stem hint for the
/// embedded class's invalid name.
fn embed_hint(abc: &Abc, tr: &Trait, hints: &mut HashMap<String, String>) {
    let Some(metadata_indexes) = &tr.metadata else {
        return;
    };
    let class_index = usize::try_from(tr.type_or_target).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_index) else {
        return;
    };
    let original = multiname_name_text(abc, instance.name);
    if is_valid_avm2_name(&original) {
        return;
    }
    for &metadata_index in metadata_indexes {
        let Some(metadata) = abc
            .metadata
            .get(usize::try_from(metadata_index).unwrap_or(usize::MAX))
        else {
            continue;
        };
        if string_at(abc, metadata.name) != "Embed" {
            continue;
        }
        for (key, value) in metadata.keys.iter().zip(&metadata.values) {
            if string_at(abc, *key) != "source" {
                continue;
            }
            let source = string_at(abc, *value);
            let file = source.rsplit(['/', '\\']).next().unwrap_or(&source);
            let stem = file.rsplit_once('.').map_or(file, |(stem, _ext)| stem);
            if let Some(candidate) = sanitized(stem) {
                hint(hints, &original, &candidate);
            }
        }
    }
}

/// Same-`disp_id` partner names (getter/setter
/// pairs share a disp id in well-formed ABC).
fn disp_pair_hints(abc: &Abc, traits: &[Trait], hints: &mut HashMap<String, String>) {
    let mut by_disp: HashMap<u32, String> = HashMap::new();
    for tr in traits {
        if matches!(tr.tag(), TRAIT_GETTER | TRAIT_SETTER | TRAIT_METHOD) && tr.slot_or_disp != 0 {
            let name = multiname_name_text(abc, tr.name);
            if is_valid_avm2_name(&name) {
                by_disp.entry(tr.slot_or_disp).or_insert(name);
            }
        }
    }
    for tr in traits {
        if matches!(tr.tag(), TRAIT_GETTER | TRAIT_SETTER | TRAIT_METHOD) && tr.slot_or_disp != 0 {
            let name = multiname_name_text(abc, tr.name);
            if !is_valid_avm2_name(&name)
                && let Some(partner) = by_disp.get(&tr.slot_or_disp)
            {
                hint(hints, &name, partner);
            }
        }
    }
}

/// Pascal form for event constants.
fn pascal_event(text: &str) -> String {
    let all_caps = text.chars().any(|c| c.is_ascii_alphabetic())
        && !text.chars().any(|c| c.is_ascii_lowercase());
    let rest: String = if all_caps {
        text.chars().skip(1).flat_map(char::to_lowercase).collect()
    } else {
        text.chars().skip(1).collect()
    };
    let first = text
        .chars()
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().collect());
    format!("{first}{rest}")
}

/// `addEventListener` handler scan (rule 5 in
/// `super::heuristic_names`): within 8 insns
/// before the call, an all-caps property or a
/// string literal is the event, the last invalid
/// property load is the handler.
pub(super) fn event_hints(abc: &Abc, body: &MethodBody, hints: &mut HashMap<String, String>) {
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    for (ip, ins) in decoded.code.iter().enumerate() {
        if ins.definition.code != CallProperty && ins.definition.code != CallPropVoid {
            continue;
        }
        let Some(&mn_index) = ins.operands.first() else {
            continue;
        };
        if multiname_name_text(abc, u32::try_from(mn_index).unwrap_or(0)) != "addEventListener" {
            continue;
        }
        let window_start = ip.saturating_sub(8);
        let mut event: Option<String> = None;
        let mut handler: Option<String> = None;
        for prev in &decoded.code[window_start..ip] {
            if prev.definition.code == PushString {
                if event.is_none()
                    && let Some(&str_index) = prev.operands.first()
                {
                    let literal = string_at(abc, u32::try_from(str_index).unwrap_or(0));
                    if !literal.is_empty()
                        && literal
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        event = Some(literal);
                    }
                }
            } else if (prev.definition.code == GetProperty || prev.definition.code == GetLex)
                && let Some(&mn) = prev.operands.first()
            {
                let text = multiname_name_text(abc, u32::try_from(mn).unwrap_or(0));
                if text.chars().any(|c| c.is_ascii_alphabetic())
                    && !text.chars().any(|c| c.is_ascii_lowercase())
                    && text.chars().all(|c| c.is_ascii_uppercase() || c == '_')
                {
                    event.get_or_insert(text);
                } else if !is_valid_avm2_name(&text) {
                    handler = Some(text);
                }
            }
        }
        if let (Some(event), Some(handler)) = (event, handler) {
            hint(hints, &handler, &format!("on{}", pascal_event(&event)));
        }
    }
}

/// Recursive trait walk (embed, disp pairs,
/// field types).
pub(super) fn walk_traits(
    abc: &Abc,
    traits: &[Trait],
    hints: &mut HashMap<String, String>,
    visited_classes: &mut HashSet<usize>,
    visited_bodies: &mut HashSet<usize>,
) {
    disp_pair_hints(abc, traits, hints);
    for tr in traits {
        let name = multiname_name_text(abc, tr.name);
        match tr.tag() {
            TRAIT_SLOT | TRAIT_CONST => {
                if !is_valid_avm2_name(&name) {
                    let type_name = multiname_name_text(abc, tr.type_or_target);
                    if is_valid_avm2_name(&type_name) {
                        hint(hints, &name, &decapitalize(&type_name));
                    }
                }
            }
            TRAIT_CLASS => {
                embed_hint(abc, tr, hints);
                let ci = usize::try_from(tr.type_or_target).unwrap_or(usize::MAX);
                if visited_classes.insert(ci) {
                    if let Some(instance) = abc.instances.get(ci) {
                        walk_traits(
                            abc,
                            &instance.traits,
                            hints,
                            visited_classes,
                            visited_bodies,
                        );
                    }
                    if let Some(class) = abc.classes.get(ci) {
                        walk_traits(abc, &class.traits, hints, visited_classes, visited_bodies);
                    }
                }
            }
            TRAIT_METHOD | TRAIT_GETTER | TRAIT_SETTER | TRAIT_FUNCTION => {
                if let Some(pos) = abc.bodies.iter().position(|b| b.method == tr.method_info())
                    && visited_bodies.insert(pos)
                    && let Some(body) = abc.bodies.get(pos)
                {
                    walk_traits(abc, &body.traits, hints, visited_classes, visited_bodies);
                }
            }
            _ => {}
        }
    }
}
