// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound-stream range population (split
//! for the layout limit).

use std::collections::HashMap;

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::sound_stream_range::SoundStreamFrameRange;

const MIN_NUM_FRAMES_NO_SOUND: i32 = 2;

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn populate_sound_stream_blocks(
    ranges_by_container: &mut HashMap<i32, Vec<SoundStreamFrameRange>>,
    container_id: i32,
    tags: &[ResolvedTag],
    swf: &Swf,
) {
    let mut ranges: Option<Vec<SoundStreamFrameRange>> = None;
    let mut range: Option<SoundStreamFrameRange> = None;
    let mut num_frames_no_sound = MIN_NUM_FRAMES_NO_SOUND;
    let mut frame_has_sound = false;
    let mut frame = 0_i32;
    let mut head_character_id = container_id;
    let mut scene_offsets: Vec<i32> = Vec::new();

    for tag in tags {
        if container_id == -1
            && let ResolvedTag::DefineSceneAndFrameLabelData(scene_data) = tag
        {
            for offset in &scene_data.scene_offsets {
                scene_offsets.push(i32::try_from(*offset).unwrap_or(i32::MAX));
            }
        }
        if matches!(
            tag,
            ResolvedTag::SoundStreamHead(_) | ResolvedTag::SoundStreamHead2(_)
        ) {
            head_character_id = container_id;
            ranges = Some(Vec::new());
            range = Some(SoundStreamFrameRange::new(container_id));
            num_frames_no_sound = MIN_NUM_FRAMES_NO_SOUND;
            if let Some(list) = &ranges {
                ranges_by_container.insert(container_id, list.clone());
            }
            continue;
        }
        if let ResolvedTag::DefineSprite(sprite) = tag {
            populate_sound_stream_blocks(
                ranges_by_container,
                sprite.sprite_id,
                &sprite.sub_tags,
                swf,
            );
        }
        if matches!(tag, ResolvedTag::ShowFrame(_)) {
            frame += 1;
            if frame_has_sound {
                num_frames_no_sound = 0;
            } else {
                num_frames_no_sound += 1;
            }
            frame_has_sound = false;
            if scene_offsets.contains(&frame)
                && range.as_ref().is_some_and(|r| r.end_frame > -1)
                && let Some(list) = &mut ranges
                && let Some(finished) = range.take()
            {
                list.push(finished);
                range = Some(SoundStreamFrameRange::new(head_character_id));
            } else if scene_offsets.contains(&frame) && range.is_some() {
                range = Some(SoundStreamFrameRange::new(head_character_id));
            }
        }
        if ranges.is_none() || range.is_none() {
            continue;
        }
        if matches!(tag, ResolvedTag::SoundStreamBlock(_)) {
            let needs_split = range.as_ref().is_some_and(|current| current.end_frame > -1)
                && num_frames_no_sound >= MIN_NUM_FRAMES_NO_SOUND;
            if needs_split
                && let Some(finished) = range.take()
                && let Some(list) = &mut ranges
            {
                list.push(finished);
                range = Some(SoundStreamFrameRange::new(head_character_id));
                num_frames_no_sound = MIN_NUM_FRAMES_NO_SOUND;
            }
            if let Some(current) = range.as_mut() {
                current.blocks.push(Box::new(tag.clone()));
                if current.start_frame == -1 {
                    current.start_frame = frame;
                }
                current.end_frame = frame;
                frame_has_sound = true;
            }
        }
    }
    if let (Some(finished), Some(list)) = (range, &mut ranges)
        && finished.end_frame > -1
    {
        list.push(finished);
    }
    if let Some(list) = ranges {
        ranges_by_container.insert(container_id, list);
    }
    let _ = swf;
}
