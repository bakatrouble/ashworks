// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound-stream range population (split
//! for the layout limit).

use std::collections::HashMap;

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::sound_stream_range::SoundStreamFrameRange;

const MIN_NUM_FRAMES_NO_SOUND: i32 = 2;

pub(super) fn populate_sound_stream_blocks(
    ranges_by_container: &mut HashMap<i32, Vec<SoundStreamFrameRange>>,
    container_id: i32,
    tags: &[ResolvedTag],
    swf: &Swf,
) {
    let mut walk = SoundBlocksWalk {
        ranges_by_container,
        container_id,
        swf,
        ranges: None,
        range: None,
        num_frames_no_sound: MIN_NUM_FRAMES_NO_SOUND,
        frame_has_sound: false,
        frame: 0,
        head_character_id: container_id,
        scene_offsets: Vec::new(),
    };
    for tag in tags {
        walk.step(tag);
    }
    walk.finish();
}

/// Sound-stream block population walk state.
struct SoundBlocksWalk<'a> {
    ranges_by_container: &'a mut HashMap<i32, Vec<SoundStreamFrameRange>>,
    container_id: i32,
    swf: &'a Swf,
    ranges: Option<Vec<SoundStreamFrameRange>>,
    range: Option<SoundStreamFrameRange>,
    num_frames_no_sound: i32,
    frame_has_sound: bool,
    frame: i32,
    head_character_id: i32,
    scene_offsets: Vec<i32>,
}

impl SoundBlocksWalk<'_> {
    /// Records top-level scene offsets.
    fn note_scene_offsets(&mut self, tag: &ResolvedTag) {
        if self.container_id == -1
            && let ResolvedTag::DefineSceneAndFrameLabelData(scene_data) = tag
        {
            for offset in &scene_data.scene_offsets {
                self.scene_offsets
                    .push(i32::try_from(*offset).unwrap_or(i32::MAX));
            }
        }
    }

    /// SoundStreamHead reset; `true` when handled.
    fn on_sound_stream_head(&mut self, tag: &ResolvedTag) -> bool {
        if matches!(
            tag,
            ResolvedTag::SoundStreamHead(_) | ResolvedTag::SoundStreamHead2(_)
        ) {
            self.head_character_id = self.container_id;
            self.ranges = Some(Vec::new());
            self.range = Some(SoundStreamFrameRange::new(self.container_id));
            self.num_frames_no_sound = MIN_NUM_FRAMES_NO_SOUND;
            if let Some(list) = &self.ranges {
                self.ranges_by_container
                    .insert(self.container_id, list.clone());
            }
            return true;
        }
        false
    }

    /// ShowFrame frame/silence tracking.
    fn on_show_frame(&mut self, tag: &ResolvedTag) {
        if matches!(tag, ResolvedTag::ShowFrame(_)) {
            self.frame += 1;
            if self.frame_has_sound {
                self.num_frames_no_sound = 0;
            } else {
                self.num_frames_no_sound += 1;
            }
            self.frame_has_sound = false;
            if self.scene_offsets.contains(&self.frame)
                && self.range.as_ref().is_some_and(|r| r.end_frame > -1)
                && let Some(list) = &mut self.ranges
                && let Some(finished) = self.range.take()
            {
                list.push(finished);
                self.range = Some(SoundStreamFrameRange::new(self.head_character_id));
            } else if self.scene_offsets.contains(&self.frame) && self.range.is_some() {
                self.range = Some(SoundStreamFrameRange::new(self.head_character_id));
            }
        }
    }

    /// SoundStreamBlock range append.
    fn on_sound_block(&mut self, tag: &ResolvedTag) {
        if matches!(tag, ResolvedTag::SoundStreamBlock(_)) {
            let needs_split = self
                .range
                .as_ref()
                .is_some_and(|current| current.end_frame > -1)
                && self.num_frames_no_sound >= MIN_NUM_FRAMES_NO_SOUND;
            if needs_split
                && let Some(finished) = self.range.take()
                && let Some(list) = &mut self.ranges
            {
                list.push(finished);
                self.range = Some(SoundStreamFrameRange::new(self.head_character_id));
                self.num_frames_no_sound = MIN_NUM_FRAMES_NO_SOUND;
            }
            if let Some(current) = self.range.as_mut() {
                current.blocks.push(Box::new(tag.clone()));
                if current.start_frame == -1 {
                    current.start_frame = self.frame;
                }
                current.end_frame = self.frame;
                self.frame_has_sound = true;
            }
        }
    }

    /// One tag step.
    fn step(&mut self, tag: &ResolvedTag) {
        self.note_scene_offsets(tag);
        if self.on_sound_stream_head(tag) {
            return;
        }
        if let ResolvedTag::DefineSprite(sprite) = tag {
            populate_sound_stream_blocks(
                self.ranges_by_container,
                sprite.sprite_id,
                &sprite.sub_tags,
                self.swf,
            );
        }
        self.on_show_frame(tag);
        if self.ranges.is_none() || self.range.is_none() {
            return;
        }
        self.on_sound_block(tag);
    }

    /// Flushes the trailing range.
    fn finish(mut self) {
        if let (Some(finished), Some(list)) = (self.range, &mut self.ranges)
            && finished.end_frame > -1
        {
            list.push(finished);
        }
        if let Some(list) = self.ranges {
            self.ranges_by_container.insert(self.container_id, list);
        }
    }
}
