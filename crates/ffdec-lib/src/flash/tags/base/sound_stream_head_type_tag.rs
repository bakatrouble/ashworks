// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.SoundStreamHeadTypeTag`
//! (Java abstract class). Documented deferrals:
//! `getRanges()` timeline assembly and the
//! MP3-bitrate probe (`isMp3HigherThan160Kbps`)
//! default to empty/false like their empty-ranges
//! upstream paths. The `SoundTag` export interface
//! is not ported.

use crate::flash::types::sound::sound_stream_frame_range::SoundStreamFrameRange;

use super::character_id_tag::CharacterIdTag;

/// Sound stream head base behavior (Java abstract
/// `SoundStreamHeadTypeTag` class, core).
pub trait SoundStreamHeadTypeTag: CharacterIdTag {
    /// Sound size flag (Java `getSoundSize`).
    fn get_sound_size(&self) -> bool;

    /// Sample count (Java `getSoundSampleCount`).
    fn get_sound_sample_count(&self) -> i64;

    /// Frame ranges (Java `getRanges`; timeline
    /// assembly deferred — empty like an
    /// unassembled stream).
    fn get_ranges(&self) -> Vec<SoundStreamFrameRange> {
        Vec::new()
    }

    /// MP3 bitrate probe (Java
    /// `isMp3HigherThan160Kbps`; MP3 frame parsing
    /// deferred — false like the empty-ranges path).
    fn is_mp3_higher_than_160_kbps(&self) -> bool {
        false
    }
}
