// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sprite validity + export/class assignment
//! (Java `SWF.checkInvalidSprites`
//! SWF.java:1786, `assignExportNamesToSymbols`
//! :2817, `assignClassesToSymbols` :2852,
//! `getExportName` :1387), split from `save`
//! for the layout limit. Imported mappings seed
//! empty (see `save` module doc).

use std::collections::{HashMap, HashSet};

use crate::flash::tags::resolved_tag::ResolvedTag;

use super::Swf;
use super::save::check_invalid_sprites_in;

impl Swf {
    /// Marks recursive sprites invalid (Java
    /// `checkInvalidSprites`, SWF.java:1786):
    /// top-level sprites failing `isSpriteValid`
    /// become `TagStub("InvalidSprite")`.
    pub fn check_invalid_sprites(&mut self) {
        check_invalid_sprites_in(&mut self.tags);
    }

    /// Assigns export names from ExportAssets
    /// tags (Java `assignExportNamesToSymbols`,
    /// SWF.java:2817; imported mapping seeds
    /// empty — see module doc).
    pub fn assign_export_names_to_symbols(&mut self) {
        self.export_name_to_character.clear();
        let mut export_names: HashMap<i32, String> = HashMap::new();
        for tag in &self.tags {
            if let ResolvedTag::ExportAssets(assets) = tag {
                for (name, tag_id) in assets.names.iter().zip(&assets.tags) {
                    if !export_names.contains_key(tag_id)
                        && !export_names.values().any(|value| value == name)
                    {
                        export_names.insert(*tag_id, name.clone());
                        self.export_name_to_character.insert(name.clone(), *tag_id);
                    }
                }
            }
        }
        for tag in &mut self.tags {
            if let Some((character_id, export_name, _)) = character_slots_mut(tag)
                && character_id != -1
            {
                *export_name = Some(export_names.get(&character_id).cloned().unwrap_or_default());
            }
        }
    }

    /// Assigns class names from SymbolClass tags
    /// (Java `assignClassesToSymbols`,
    /// SWF.java:2852; imported mapping seeds
    /// empty — see module doc).
    pub fn assign_classes_to_symbols(&mut self) {
        // character id -> class names (insertion ordered, deduped)
        let mut classes: HashMap<i32, Vec<String>> = HashMap::new();
        let mut unique_classes: HashSet<String> = HashSet::new();
        for tag in &self.tags {
            if let ResolvedTag::SymbolClass(symbol) = tag {
                for (name, tag_id) in symbol.names.iter().zip(&symbol.tags) {
                    classes.entry(*tag_id).or_default();
                    if unique_classes.contains(name) {
                        continue;
                    }
                    unique_classes.insert(name.clone());
                    if let Some(list) = classes.get_mut(tag_id)
                        && !list.contains(name)
                    {
                        list.push(name.clone());
                    }
                }
            }
        }
        for tag in &mut self.tags {
            if let Some((character_id, _, class_names)) = character_slots_mut(tag)
                && character_id != -1
            {
                let assigned = classes.get(&character_id).cloned().unwrap_or_default();
                set_class_names(class_names, assigned);
            }
        }
        self.class_to_character_id.clear();
        for (character_id, names) in &classes {
            for name in names {
                self.class_to_character_id
                    .insert(name.clone(), *character_id);
            }
        }
    }

    /// Export name for a character (Java
    /// `getExportName`, SWF.java:1387): `None`
    /// when the character or its storage is
    /// absent (Java `null`), else the assigned
    /// name (possibly empty).
    #[must_use]
    pub fn get_export_name(&self, character_id: i32) -> Option<String> {
        let tag = self.get_character(character_id)?;
        character_slots(tag).map(|(_, export_name, _)| export_name.clone())?
    }

    /// Character id by class name (Java
    /// `classToCharacterId` lookup populated by
    /// `assignClassesToSymbols`, SWF.java:2852).
    #[must_use]
    pub fn get_character_id_by_class(&self, class_name: &str) -> Option<i32> {
        self.class_to_character_id.get(class_name).copied()
    }
}

fn set_class_names(slot: &mut Vec<String>, names: Vec<String>) {
    // Java CharacterTag.setClassNames copy/dedup
    // semantics live in the trait default; the
    // slot borrow here ports the same dedup.
    let mut deduped: Vec<String> = Vec::new();
    for name in names {
        if !deduped.contains(&name) {
            deduped.push(name);
        }
    }
    *slot = deduped;
}

/// Character storage slots (character id,
/// export name, class names) for variants with
/// `CharacterTag` storage; `None` otherwise
/// (video-stream tags lack storage in the port
/// — pre-existing gap, see module doc).
fn character_slots(tag: &ResolvedTag) -> Option<(i32, &Option<String>, &Vec<String>)> {
    use crate::flash::types::has_character_id::HasCharacterId;
    match tag {
        ResolvedTag::DefineBinaryData(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineButton(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineButton2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineEditText(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineFont(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont2(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont3(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineFont4(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineMorphShape(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineMorphShape2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineShape2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape3(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineShape4(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineSound(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineSprite(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineText(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineText2(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineExternalSound(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineBits(t) => Some((t.get_character_id(), &t.export_name, &t.class_names)),
        ResolvedTag::DefineBitsJpeg2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineBitsJpeg3(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineBitsJpeg4(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineBitsLossless(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            Some((t.get_character_id(), &t.export_name, &t.class_names))
        }
        _ => None,
    }
}

fn character_slots_mut(
    tag: &mut ResolvedTag,
) -> Option<(i32, &mut Option<String>, &mut Vec<String>)> {
    use crate::flash::types::has_character_id::HasCharacterId;
    match tag {
        ResolvedTag::DefineBinaryData(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineButton(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineButton2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineEditText(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont3(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineFont4(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineMorphShape(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineMorphShape2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape3(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineShape4(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineSound(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineSprite(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineText(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineText2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineExternalSound(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBits(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBitsJpeg2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBitsJpeg3(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBitsJpeg4(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBitsLossless(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            Some((t.get_character_id(), &mut t.export_name, &mut t.class_names))
        }
        _ => None,
    }
}
