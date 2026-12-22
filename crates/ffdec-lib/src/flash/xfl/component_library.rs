// SPDX-License-Identifier: LGPL-3.0-or-later
//! Standard CS6 library naming (Java
//! `ComponentLibrary`, `ComponentLibrary.java:42-189`),
//! ported onto resolved tags. Restores
//! `Component Assets/...` paths for matched
//! components and their skin dependencies
//! before symbol references are written.
//!
//! Deviations (documented): needed-character
//! walks use the port's per-tag references
//! (sprite placements via the timeline
//! builder plus direct StartSound/StartSound2/
//! VideoFrame scans, button records, shape
//! bitmap fills, text fonts) instead of Java
//! `getNeededCharacters` per tag; imported
//! characters do not exist in the port model
//! (never skipped as such).

use std::collections::{BTreeMap, HashSet, VecDeque};

use indexmap::IndexSet;

use crate::flash::swf::Swf;
use crate::flash::tags::define_sprite_tag::DefineSpriteTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::build_timeline;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::flash::xfl::converter::character::character_id;
use crate::flash::xfl::converter::character::is_image;
use crate::flash::xfl::converter::character::is_morph_shape;
use crate::flash::xfl::converter::character::is_shape;

const ASSETS: &str = "Component Assets";
const ASSETS_XML: &str = include_str!("resources/component_assets.xml");

/// Standard asset name tables (Java
/// `ComponentLibrary` ctor maps).
#[derive(Debug, Clone, Default)]
pub struct ComponentLibrary {
    linked_names: BTreeMap<String, String>,
    generated_names: BTreeMap<String, String>,
}

impl ComponentLibrary {
    /// Parse the embedded asset tables.
    #[must_use]
    pub fn new() -> Self {
        let mut library = Self::default();
        if let Ok(document) = roxmltree::Document::parse(ASSETS_XML) {
            for asset in document
                .root()
                .descendants()
                .filter(|node| node.is_element() && node.tag_name().name() == "asset")
            {
                let attr = |name: &str| {
                    asset
                        .attributes()
                        .find(|a| a.name() == name)
                        .map(|a| a.value().to_string())
                };
                if let (Some(class), Some(name)) = (attr("className"), attr("name")) {
                    library.linked_names.insert(class, name);
                } else if let (Some(generated), Some(name)) = (attr("generatedClass"), attr("name"))
                {
                    library.generated_names.insert(generated, name);
                }
            }
        }
        library
    }

    fn asset_name(
        &self,
        class_names_by_id: &BTreeMap<i32, Vec<String>>,
        character_id: i32,
    ) -> Option<String> {
        let class_names = class_names_by_id.get(&character_id)?;
        for class_name in class_names {
            if let Some(name) = self.linked_names.get(class_name) {
                return Some(name.clone());
            }
            if let Some(dot) = class_name.rfind('.')
                && class_name[..dot].ends_with("_fla")
            {
                let simple = &class_name[dot + 1..];
                let generated = match simple.rfind('_') {
                    Some(pos)
                        if simple[pos + 1..].chars().all(|c| c.is_ascii_digit())
                            && simple[pos + 1..].chars().next().is_some() =>
                    {
                        &simple[..pos]
                    }
                    _ => simple,
                };
                if let Some(name) = self.generated_names.get(generated) {
                    return Some(name.clone());
                }
            }
        }
        None
    }

    /// Initialize library names for components
    /// and their owned skins (Java
    /// `initializeNames`). Returns the folder set
    /// in first-seen order over `names` (character-id
    /// order); a hash set here made `DOMDocument.xml`
    /// folder order run-dependent.
    #[must_use]
    pub fn initialize_names(
        &self,
        swf: &Swf,
        characters: &HashSet<i32>,
        components: &BTreeMap<i32, ComponentDefinition>,
        component_classes: &HashSet<String>,
        names: &mut BTreeMap<i32, String>,
    ) -> IndexSet<String> {
        let class_names_by_id = class_names_by_id(swf);
        let mut used: HashSet<String> = names.values().map(|n| n.to_lowercase()).collect();
        let mut roots: BTreeMap<i32, String> = BTreeMap::new();
        for (id, definition) in components {
            if characters.contains(id) {
                let name = unique_name(&definition.name, &mut used);
                roots.insert(*id, name);
            }
        }
        let mut ordered: Vec<i32> = characters.iter().copied().collect();
        ordered.sort_unstable();
        for id in ordered {
            if roots.contains_key(&id) {
                continue;
            }
            if let Some(path) = self.asset_name(&class_names_by_id, id) {
                let name = unique_name(&path, &mut used);
                roots.insert(id, name);
            }
        }
        let owners = skin_owners(
            swf,
            characters,
            &roots,
            &class_names_by_id,
            component_classes,
        );
        for (id, path) in roots {
            names.insert(id, path);
        }
        for (child_id, owner_set) in owners {
            let owner = if owner_set.len() == 1 {
                owner_set
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| format!("{ASSETS}/Shared"))
            } else {
                format!("{ASSETS}/Shared")
            };
            let basename = format!(
                "{} {child_id}",
                if is_image_id(swf, child_id) {
                    "Bitmap"
                } else {
                    "Symbol"
                }
            );
            let name = unique_name(&format!("{owner}/{basename}"), &mut used);
            names.insert(child_id, name);
        }
        let mut folders: IndexSet<String> = IndexSet::new();
        for name in names.values() {
            let mut parent = folder(name);
            while let Some(p) = parent {
                folders.insert(p.clone());
                parent = folder(&p);
            }
        }
        folders
    }
}

fn class_names_by_id(swf: &Swf) -> BTreeMap<i32, Vec<String>> {
    let mut by_id: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for (class, id) in &swf.class_to_character_id {
        by_id.entry(*id).or_default().push(class.clone());
    }
    by_id
}

fn unique_name(desired: &str, used: &mut HashSet<String>) -> String {
    let mut name = desired.to_string();
    let mut suffix = 2_i32;
    while !used.insert(name.to_lowercase()) {
        name = format!("{desired} {suffix}");
        suffix += 1;
    }
    name
}

fn folder(path: &str) -> Option<String> {
    path.rfind('/').map(|slash| path[..slash].to_string())
}

fn is_image_id(swf: &Swf, character_id: i32) -> bool {
    swf.get_character(character_id).is_some_and(is_image)
}

fn is_queueable(tag: &ResolvedTag) -> bool {
    // Java: skip FontTag; keep Timelined/Image/Shape/Morph only.
    is_image(tag)
        || is_shape(tag)
        || is_morph_shape(tag)
        || matches!(tag, ResolvedTag::DefineSprite(_))
}

/// Sprite sound/video reference ids (Java
/// `DefineSpriteTag.getNeededCharacters`
/// :486-497 folds StartSound / StartSound2
/// by sound class / VideoFrame references,
/// which the timeline builder does not
/// surface).
fn sprite_sound_video_ids(swf: &Swf, sprite: &DefineSpriteTag) -> Vec<i32> {
    let mut ids: Vec<i32> = Vec::new();
    for sub_tag in &sprite.sub_tags {
        match sub_tag {
            ResolvedTag::StartSound(sound) => ids.push(sound.sound_id),
            ResolvedTag::StartSound2(sound) => {
                if let Some(dep) = swf.get_character_by_class(&sound.sound_class_name)
                    && let Some(id) = character_id(dep)
                {
                    ids.push(id);
                }
            }
            ResolvedTag::VideoFrame(frame) => ids.push(frame.stream_id),
            _ => {}
        }
    }
    ids
}

/// Direct needed character ids for one tag
/// (Java `getNeededCharacters` approximation
/// over the port's resolved tags).
#[must_use]
pub fn needed_ids(swf: &Swf, tag: &ResolvedTag) -> Vec<i32> {
    let mut needed: Vec<i32> = Vec::new();
    let mut push = |id: i32| {
        if id > 0 && !needed.contains(&id) {
            needed.push(id);
        }
    };
    match tag {
        ResolvedTag::DefineSprite(sprite) => {
            let timeline = build_timeline(swf, &sprite.sub_tags, sprite.sprite_id);
            for frame in &timeline.frames {
                for state in frame.layers.values() {
                    if state.character_id > 0 {
                        push(state.character_id);
                    }
                    if let Some(class) = &state.class_name
                        && let Some(dep) = swf.get_character_by_class(class)
                        && let Some(id) = character_id(dep)
                    {
                        push(id);
                    }
                }
            }
            for id in sprite_sound_video_ids(swf, sprite) {
                push(id);
            }
        }
        ResolvedTag::DefineButton(button) => {
            for record in &button.characters {
                push(record.character_id);
            }
        }
        ResolvedTag::DefineButton2(button) => {
            for record in &button.characters {
                push(record.character_id);
            }
        }
        ResolvedTag::DefineShape(shape) => shape_fills_needed(&shape.shapes, &mut push),
        ResolvedTag::DefineShape2(shape) => shape_fills_needed(&shape.shapes, &mut push),
        ResolvedTag::DefineShape3(shape) => shape_fills_needed(&shape.shapes, &mut push),
        ResolvedTag::DefineShape4(shape) => shape_fills_needed(&shape.shapes, &mut push),
        ResolvedTag::DefineMorphShape(morph) => {
            for fill in &morph.morph_fill_styles.fill_styles {
                push(fill.bitmap_id);
            }
        }
        ResolvedTag::DefineMorphShape2(morph) => {
            for fill in &morph.morph_fill_styles.fill_styles {
                push(fill.bitmap_id);
            }
        }
        ResolvedTag::DefineText(text) => {
            for record in &text.text_records {
                if record.style_flags_has_font {
                    push(record.font_id);
                }
            }
        }
        ResolvedTag::DefineText2(text) => {
            for record in &text.text_records {
                if record.style_flags_has_font {
                    push(record.font_id);
                }
            }
        }
        ResolvedTag::DefineEditText(text) => {
            push(text.font_id);
        }
        _ => {}
    }
    needed
}

fn shape_fills_needed(shapes: &ShapeWithStyle, push: &mut impl FnMut(i32)) {
    for fill in &shapes.fill_styles.fill_styles {
        if fill.bitmap_id > 0 {
            push(fill.bitmap_id);
        }
    }
    if let LineStyleArray::V2(lines) = &shapes.line_styles {
        for line in lines {
            if let Some(fill_type) = &line.fill_type
                && fill_type.bitmap_id > 0
            {
                push(fill_type.bitmap_id);
            }
        }
    }
}

fn skin_owners(
    swf: &Swf,
    characters: &HashSet<i32>,
    roots: &BTreeMap<i32, String>,
    class_names_by_id: &BTreeMap<i32, Vec<String>>,
    component_classes: &HashSet<String>,
) -> BTreeMap<i32, HashSet<String>> {
    let mut owners: BTreeMap<i32, HashSet<String>> = BTreeMap::new();
    for (root_id, root_name) in roots {
        let owner = folder(root_name).unwrap_or_else(|| format!("{ASSETS}/{root_name}Skins"));
        let mut visited: HashSet<i32> = HashSet::new();
        let mut queue: VecDeque<i32> = VecDeque::new();
        queue.push_back(*root_id);
        while let Some(current) = queue.pop_front() {
            let _ = current;
            if !visited.insert(current) {
                continue;
            }
            let Some(tag) = swf.get_character(current) else {
                continue;
            };
            for child_id in needed_ids(swf, tag) {
                if !characters.contains(&child_id) || roots.contains_key(&child_id) {
                    continue;
                }
                let Some(child) = swf.get_character(child_id) else {
                    continue;
                };
                if class_names_by_id
                    .get(&child_id)
                    .is_some_and(|classes| classes.iter().any(|c| component_classes.contains(c)))
                {
                    continue;
                }
                // Font faces and nonvisual media have separate rules.
                if !is_queueable(child) {
                    continue;
                }
                owners.entry(child_id).or_default().insert(owner.clone());
                queue.push_back(child_id);
            }
        }
    }
    owners
}
