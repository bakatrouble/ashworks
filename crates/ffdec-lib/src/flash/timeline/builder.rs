// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `Timeline.java`:
//! `initialize()` tag walk + getters +
//! sound-stream ranges + AS2 package tree +
//! button depth-max-frame map over the
//! port's resolved tags (rendering deferred
//! — see `super` module doc).

use std::collections::{HashMap, HashSet};

use crate::flash::swf::Swf;
use crate::flash::tags::base::depth_tag::DepthTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::has_character_id::HasCharacterId;

use super::as2_package::{As2Package, create_as_packages};
use super::depth_state::DepthState;
use super::frame::Frame;
use super::scene::Scene;
use super::sound_stream_range::SoundStreamFrameRange;

/// Ported timeline (Java `Timeline` core;
/// eager initialization instead of lazy
/// `ensureInitialized`).
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    /// Frames (Java `frames`).
    pub frames: Vec<Frame>,
    /// Maximum depth (Java `maxDepth`).
    pub max_depth: i32,
    /// Depth -> last full frame (Java
    /// `depthMaxFrame`).
    pub depth_max_frame: HashMap<i32, i32>,
    /// Depth -> last button frame (Java
    /// `depthMaxFrameButtons`; non-button
    /// timelines copy `depthMaxFrame`).
    pub depth_max_frame_buttons: HashMap<i32, i32>,
    /// Scenes (Java `scenes`).
    pub scenes: Vec<Scene>,
    /// Label -> frame index (Java
    /// `labelToFrame`).
    pub label_to_frame: HashMap<String, i32>,
    /// Non-frame tags (Java `otherTags`).
    pub other_tags: Vec<ResolvedTag>,
    /// ASM source tags (Java `asmSources`):
    /// DoAction/DoInitAction clones.
    pub asm_sources: Vec<ResolvedTag>,
    /// ASM source index -> frame (Java
    /// `actionFrames`).
    pub action_frames: Vec<(usize, i32)>,
    /// Sound stream ranges by container id
    /// (Java `soundStreamRanges`).
    pub sound_stream_ranges: HashMap<i32, Vec<SoundStreamFrameRange>>,
    /// AS2 package tree (Java
    /// `as2RootPackage`; filled by
    /// `create_as_packages` at build end).
    pub as2_root_package: As2Package,
    /// Container id (Java `id`; 0 = main).
    pub id: i32,
}

impl Timeline {
    /// Frames (Java `getFrames`).
    #[must_use]
    pub fn get_frames(&self) -> &[Frame] {
        &self.frames
    }

    /// Frame by index (Java `getFrame`).
    #[must_use]
    pub fn get_frame(&self, index: i32) -> Option<&Frame> {
        usize::try_from(index)
            .ok()
            .and_then(|pos| self.frames.get(pos))
    }

    /// Depth state (Java `getDepthState`).
    #[must_use]
    pub fn get_depth_state(&self, frame: i32, depth: i32) -> Option<&DepthState> {
        self.get_frame(frame).and_then(|fr| fr.layers.get(&depth))
    }

    /// Frame count (Java `getFrameCount`).
    #[must_use]
    pub fn get_frame_count(&self) -> i32 {
        i32::try_from(self.frames.len()).unwrap_or(i32::MAX)
    }

    /// Real frame count (Java
    /// `getRealFrameCount`).
    #[must_use]
    pub fn get_real_frame_count(&self) -> i32 {
        let mut cnt = 1_i32;
        for frame in self.frames.iter().skip(1) {
            if !frame.actions.is_empty() {
                cnt += 1;
                continue;
            }
            if frame.layers_changed {
                cnt += 1;
            }
        }
        cnt
    }

    /// Maximum depth (Java `getMaxDepth`).
    #[must_use]
    pub const fn get_max_depth(&self) -> i32 {
        self.max_depth
    }

    /// Frame with a label (Java
    /// `getFrameWithLabel`).
    #[must_use]
    pub fn get_frame_with_label(&self, label: &str) -> i32 {
        self.label_to_frame.get(label).copied().unwrap_or(-1)
    }

    /// Frame for an ASM source by index into
    /// `asm_sources` (Java `getFrameForAction`).
    #[must_use]
    pub fn get_frame_for_action(&self, asm_index: usize) -> i32 {
        self.action_frames
            .iter()
            .find(|(pos, _)| *pos == asm_index)
            .map_or(-1, |(_, frame)| *frame)
    }

    /// Appends a frame (Java `addFrame`).
    pub fn add_frame(&mut self, frame: Frame) {
        let frame_idx = i32::try_from(self.frames.len()).unwrap_or(i32::MAX);
        for depth in frame.layers.keys() {
            self.depth_max_frame.insert(*depth, frame_idx);
        }
        self.frames.push(frame);
        self.max_depth = self.max_depth_internal();
        self.depth_max_frame_buttons
            .clone_from(&self.depth_max_frame);
    }

    fn max_depth_internal(&self) -> i32 {
        let mut max_depth = 0_i32;
        for frame in &self.frames {
            for state in frame.layers.values() {
                max_depth = max_depth.max(state.depth).max(state.clip_depth);
            }
        }
        max_depth
    }
}

/// Cyclic sprite character ids (Java
/// `SWF.getCyclicCharacters` port: sprites
/// that transitively place themselves).
///
/// FLEX-271 performance adaptation (result
/// identical): the scan used to clone every
/// sprite's `sub_tags` and re-walk with a fresh
/// `HashSet` visited per start sprite, and
/// `build_timeline` recomputed it on every call
/// (per symbol, inside the parallel conversion
/// pool). It now builds a placed-sprite
/// adjacency once (ids only, no tag clones) and
/// marks visited by generation stamp; callers
/// on hot paths use [`Swf::cyclic_characters_cached`]
/// so the whole-SWF scan runs once per `Swf`.
/// Placed-sprite adjacency: sprite ids in
/// character order, their slot index map, and
/// per-sprite placed sprite ids (tag order,
/// duplicates kept, as the original scan did).
fn placed_sprite_adjacency(swf: &Swf) -> (Vec<i32>, HashMap<i32, usize>, Vec<Vec<i32>>) {
    let mut sprite_ids: Vec<i32> = Vec::new();
    let mut adjacency: Vec<Vec<i32>> = Vec::new();
    for id in swf.character_ids() {
        if matches!(swf.get_character(id), Some(ResolvedTag::DefineSprite(_))) {
            sprite_ids.push(id);
            adjacency.push(Vec::new());
        }
    }
    let index_of: HashMap<i32, usize> = sprite_ids
        .iter()
        .enumerate()
        .map(|(index, id)| (*id, index))
        .collect();
    for (slot, id) in sprite_ids.iter().enumerate() {
        let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(*id) else {
            continue;
        };
        for tag in &sprite.sub_tags {
            let character_id = match tag {
                ResolvedTag::PlaceObject(po) => po.get_character_id(),
                ResolvedTag::PlaceObject2(po) => po.get_character_id(),
                ResolvedTag::PlaceObject3(po) => po.get_character_id(),
                ResolvedTag::PlaceObject4(po) => po.get_character_id(),
                _ => continue,
            };
            if index_of.contains_key(&character_id) {
                adjacency[slot].push(character_id);
            }
        }
    }
    (sprite_ids, index_of, adjacency)
}

#[must_use]
#[allow(
    clippy::cognitive_complexity,
    reason = "generation-stamped DFS mirrors the original per-start walk"
)]
pub fn cyclic_characters(swf: &Swf) -> HashSet<i32> {
    let (sprite_ids, index_of, adjacency) = placed_sprite_adjacency(swf);
    let mut cyclic: HashSet<i32> = HashSet::new();
    let mut visited_gen: Vec<u32> = vec![0; sprite_ids.len()];
    let mut generation: u32 = 0;
    let mut stack: Vec<usize> = Vec::new();
    for (start_slot, start_id) in sprite_ids.iter().enumerate() {
        generation = generation.wrapping_add(1).max(1);
        if generation == u32::MAX {
            visited_gen.fill(0);
            generation = 1;
        }
        stack.clear();
        for placed in &adjacency[start_slot] {
            if let Some(&pos) = index_of.get(placed) {
                stack.push(pos);
            }
        }
        while let Some(current_slot) = stack.pop() {
            if current_slot == start_slot {
                cyclic.insert(*start_id);
                break;
            }
            if visited_gen[current_slot] == generation {
                continue;
            }
            visited_gen[current_slot] = generation;
            for placed in &adjacency[current_slot] {
                if let Some(&pos) = index_of.get(placed) {
                    stack.push(pos);
                }
            }
        }
    }
    cyclic
}

impl Swf {
    /// Cached cyclic sprite ids (FLEX-271): the
    /// once-per-`Swf` scan shared by every
    /// `build_timeline` call, including pool
    /// workers converting symbols in parallel.
    #[must_use]
    pub(crate) fn cyclic_characters_cached(&self) -> &HashSet<i32> {
        self.cyclic_characters_once
            .get_or_init(|| cyclic_characters(self))
    }
}

/// Builds a timeline (Java `Timeline`
/// constructor + `initialize`).
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java initialize ports section-by-section"
)]
#[must_use]
pub fn build_timeline(swf: &Swf, tags: &[ResolvedTag], id: i32) -> Timeline {
    let cyclic = swf.cyclic_characters_cached();
    let mut timeline = Timeline {
        id,
        ..Timeline::default()
    };
    let mut frame_idx = 0_i32;
    let mut frame = Frame::new(frame_idx);
    frame_idx += 1;
    frame.layers_changed = true;
    let mut new_frame_needed = false;
    let mut prev_scene: Option<usize> = None;
    let mut depth_max_frame: HashMap<i32, i32> = HashMap::new();
    let mut full_depths: HashSet<i32> = HashSet::new();

    for tag in tags {
        new_frame_needed = true;
        let tag_id = tag.tag().id;
        let is_nested =
            crate::flash::tags::show_frame_tag::ShowFrameTag::is_nested_tag_type(tag_id);
        if is_nested {
            frame.inner_tags.push(tag.clone());
        }
        frame.all_inner_tags.push(tag.clone());

        if id == 0
            && let ResolvedTag::DefineSceneAndFrameLabelData(scene_data) = tag
        {
            timeline.scenes.clear();
            for (name, offset) in scene_data.scene_names.iter().zip(&scene_data.scene_offsets) {
                let start = i32::try_from(*offset).unwrap_or(i32::MAX);
                timeline.scenes.push(Scene::new(start, -1, name.clone()));
                let current = timeline.scenes.len() - 1;
                if let Some(prev_idx) = prev_scene
                    && let Some(prev) = timeline.scenes.get_mut(prev_idx)
                {
                    prev.end_frame = start - 1;
                }
                prev_scene = Some(current);
            }
        }

        // ASM source containers (DoAction
        // family; see module doc).
        let mut asm_index: Option<usize> = None;
        if matches!(tag, ResolvedTag::DoAction(_) | ResolvedTag::DoInitAction(_)) {
            asm_index = Some(timeline.asm_sources.len());
            timeline.asm_sources.push(tag.clone());
        }

        match tag {
            ResolvedTag::FrameLabel(label_tag) => {
                frame.labels.push(label_tag.name.clone());
                frame.named_anchors.push(label_tag.named_anchor);
                timeline.label_to_frame.insert(
                    label_tag.name.clone(),
                    i32::try_from(timeline.frames.len()).unwrap_or(i32::MAX),
                );
            }
            ResolvedTag::StartSound(sound) => {
                frame.sounds.push(sound.sound_id);
                frame.sound_classes.push(None);
                frame.sound_infos.push(sound.sound_info.clone());
            }
            ResolvedTag::StartSound2(sound) => {
                frame.sounds.push(-1);
                frame
                    .sound_classes
                    .push(Some(sound.sound_class_name.clone()));
                frame.sound_infos.push(sound.sound_info.clone());
            }
            ResolvedTag::SetBackgroundColor(bg) => {
                frame.background_color = bg.background_color;
            }
            ResolvedTag::PlaceObject(_)
            | ResolvedTag::PlaceObject2(_)
            | ResolvedTag::PlaceObject3(_)
            | ResolvedTag::PlaceObject4(_) => {
                place_object(&mut frame, tag, swf, cyclic, &mut full_depths);
            }
            ResolvedTag::RemoveObject(remove) => {
                remove_object(&mut frame, remove.get_depth(), &mut full_depths);
            }
            ResolvedTag::RemoveObject2(remove) => {
                remove_object(&mut frame, remove.get_depth(), &mut full_depths);
            }
            ResolvedTag::DoAction(action) => {
                frame.actions.push(action.clone());
                if let Some(source_index) = asm_index {
                    timeline.action_frames.push((source_index, frame.frame));
                }
            }
            ResolvedTag::ShowFrame(_) => {
                frame.show_frame_tag = Some(Box::new(tag.clone()));
                let shown_index = frame.frame;
                let successor = Frame::next_frame(&frame, frame_idx);
                timeline
                    .frames
                    .push(std::mem::replace(&mut frame, successor));
                frame_idx += 1;
                let _ = shown_index;
                for depth in &full_depths {
                    depth_max_frame.insert(*depth, frame_idx - 2);
                }
                new_frame_needed = false;
            }
            ResolvedTag::DoInitAction(_) => {
                // ASM source only (recorded above).
            }
            _ => {
                timeline.other_tags.push(tag.clone());
            }
        }
    }
    if new_frame_needed {
        timeline.frames.push(frame);
        for depth in &full_depths {
            depth_max_frame.insert(*depth, frame_idx - 1);
        }
    }
    if let Some(prev_idx) = prev_scene
        && let Some(prev) = timeline.scenes.get_mut(prev_idx)
    {
        prev.end_frame = i32::try_from(timeline.frames.len()).unwrap_or(0) - 1;
    }
    timeline.depth_max_frame = depth_max_frame;
    timeline.max_depth = timeline.max_depth_internal();
    timeline.depth_max_frame_buttons = calculate_depth_max_frame_buttons(
        swf,
        id,
        &timeline.frames,
        timeline.max_depth,
        &timeline.depth_max_frame,
    );
    timeline.as2_root_package = create_as_packages(swf, &timeline.asm_sources);
    if id == 0 {
        populate_sound_stream_blocks(&mut timeline.sound_stream_ranges, -1, tags, swf);
    }
    timeline
}

fn remove_object(frame: &mut Frame, depth: i32, full_depths: &mut HashSet<i32>) {
    full_depths.remove(&depth);
    frame.layers.remove(&depth);
    frame.layers_changed = true;
}

/// Button depth-max-frame map (Java
/// `calculateMaxDepthFramesButtons`,
/// Timeline.java:805-826): button timelines
/// record the last frame holding each depth
/// outside the button's empty-frame set;
/// other timelines copy `depthMaxFrame`.
fn calculate_depth_max_frame_buttons(
    swf: &Swf,
    id: i32,
    frames: &[Frame],
    max_depth: i32,
    fallback: &HashMap<i32, i32>,
) -> HashMap<i32, i32> {
    let empty_frames = match swf.get_character(id) {
        Some(ResolvedTag::DefineButton(button)) => button.get_empty_frames(),
        Some(ResolvedTag::DefineButton2(button)) => button.get_empty_frames(),
        _ => return fallback.clone(),
    };
    let mut result: HashMap<i32, i32> = HashMap::new();
    for depth in 0..=max_depth {
        for (f, frame) in frames.iter().enumerate().rev() {
            let f_i32 = i32::try_from(f).unwrap_or(i32::MAX);
            if frame.layers.contains_key(&depth) && !empty_frames.contains(&f_i32) {
                result.insert(depth, f_i32);
                break;
            }
        }
    }
    result
}

use super::place::place_object;
use super::sound::populate_sound_stream_blocks;
