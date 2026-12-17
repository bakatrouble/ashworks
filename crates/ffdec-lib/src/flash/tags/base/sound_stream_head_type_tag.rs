// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.SoundStreamHeadTypeTag`
//! (Java abstract class). `getRanges` assembly
//! landed (FLEX-224): the main timeline is
//! built and its populated ranges returned
//! (Java `swf.getTimeline().getSoundStreamBlocks(this)`,
//! SoundStreamHeadTag.java:214-218). Deviation:
//! Java's populate step mutates the head tag
//! (`setCharacterId(containerId)`,
//! Timeline.java:915); the port's tags are
//! immutable during the walk, so sprite-
//! contained heads (virtual id still -1)
//! resolve to the main container's ranges —
//! the upstream quirk for unassigned heads.
//! The `SoundTag` export interface is not
//! ported.

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::build_timeline;
use crate::flash::timeline::sound_stream_range::SoundStreamFrameRange;

use super::character_id_tag::CharacterIdTag;

/// Sound stream head base behavior (Java abstract
/// `SoundStreamHeadTypeTag` class, core).
pub trait SoundStreamHeadTypeTag: CharacterIdTag {
    /// Sound size flag (Java `getSoundSize`).
    fn get_sound_size(&self) -> bool;

    /// Sample count (Java `getSoundSampleCount`).
    fn get_sound_sample_count(&self) -> i64;

    /// Frame ranges (Java `getRanges`): main
    /// timeline ranges for this head's
    /// container (Java `getSoundStreamBlocks`).
    fn get_ranges(&self, swf: &Swf) -> Vec<SoundStreamFrameRange> {
        let timeline = build_timeline(swf, &swf.tags, 0);
        timeline
            .sound_stream_ranges
            .get(&self.get_character_id())
            .cloned()
            .unwrap_or_default()
    }

    /// MP3 bitrate probe (Java
    /// `isMp3HigherThan160Kbps`): first range
    /// block's first MP3 frame bitrate over
    /// 160 kbps. Deviation: sync scan for the
    /// first frame header instead of the full
    /// `MP3SOUNDDATA` parse (bitrate is the
    /// only field consulted).
    fn is_mp3_higher_than_160_kbps(&self, swf: &Swf) -> bool {
        let ranges = self.get_ranges(swf);
        let Some(first_block) = ranges.first().and_then(|r| r.blocks.first()) else {
            return false;
        };
        let ResolvedTag::SoundStreamBlock(block) = &**first_block else {
            return false;
        };
        let data = block.stream_sound_data.get_range_data();
        mp3_first_frame_bitrate_kbps(&data).is_some_and(|kbps| kbps > 160)
    }
}

/// First MP3 frame bitrate in kbps (Java
/// `MP3FRAME.getBitRate() / 1000` over the
/// first `MP3SOUNDDATA` frame): version/
/// layer bitrate tables, free-format and
/// bad indices yield `None`.
fn mp3_first_frame_bitrate_kbps(data: &[u8]) -> Option<i32> {
    let scan_end = data.len().saturating_sub(3).min(64);
    for i in 0..scan_end {
        if data[i] != 0xFF || data[i + 1] & 0xE0 != 0xE0 {
            continue;
        }
        let header = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
        let version = (header >> 19) & 0b11;
        let layer = (header >> 17) & 0b11;
        let bitrate_index = usize::try_from((header >> 12) & 0xF).ok()?;
        if version == 1 || layer == 0 || bitrate_index == 0 || bitrate_index == 15 {
            continue;
        }
        let table: &[i32] = match (version, layer) {
            (3, 3) => &[
                0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
            ],
            (3, 2) => &[
                0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
            ],
            (3, _) => &[
                0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ],
            (_, 3) => &[
                0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
            ],
            _ => &[0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
        };
        return table.get(bitrate_index).copied().filter(|kbps| *kbps > 0);
    }
    None
}
