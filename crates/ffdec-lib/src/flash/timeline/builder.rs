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
#[must_use]
pub fn cyclic_characters(swf: &Swf) -> HashSet<i32> {
    fn placed_sprites(
        swf: &Swf,
        tags: &[ResolvedTag],
        sprite_ids: &HashSet<i32>,
        out: &mut Vec<i32>,
    ) {
        for tag in tags {
            let character_id = match tag {
                ResolvedTag::PlaceObject(po) => po.get_character_id(),
                ResolvedTag::PlaceObject2(po) => po.get_character_id(),
                ResolvedTag::PlaceObject3(po) => po.get_character_id(),
                ResolvedTag::PlaceObject4(po) => po.get_character_id(),
                _ => continue,
            };
            if sprite_ids.contains(&character_id) {
                out.push(character_id);
            }
            let _ = swf;
        }
    }

    let mut sprite_tags: HashMap<i32, Vec<ResolvedTag>> = HashMap::new();
    for id in swf.character_ids() {
        if let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(id) {
            sprite_tags.insert(id, sprite.sub_tags.clone());
        }
    }
    let sprite_ids: HashSet<i32> = sprite_tags.keys().copied().collect();
    let mut cyclic: HashSet<i32> = HashSet::new();
    for start in &sprite_ids {
        let mut visited: HashSet<i32> = HashSet::new();
        let mut stack: Vec<i32> = Vec::new();
        if let Some(tags) = sprite_tags.get(start) {
            placed_sprites(swf, tags, &sprite_ids, &mut stack);
        }
        while let Some(current) = stack.pop() {
            if current == *start {
                cyclic.insert(*start);
                break;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(tags) = sprite_tags.get(&current) {
                placed_sprites(swf, tags, &sprite_ids, &mut stack);
            }
        }
    }
    cyclic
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
    let cyclic = cyclic_characters(swf);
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
                place_object(&mut frame, tag, swf, &cyclic, &mut full_depths);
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
