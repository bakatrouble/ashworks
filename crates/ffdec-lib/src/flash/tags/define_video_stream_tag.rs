// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineVideoStreamTag`.
//! Documented deferrals: the `DrawableTag`/
//! `BoundedTag` bounds and `Timelined` frame
//! machinery (media playback/rendering state) are
//! not ported; only the character fields are.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// DefineVideoStream tag (Java `DefineVideoStreamTag`).
#[derive(Debug, Clone)]
pub struct DefineVideoStreamTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Frame count (Java `numFrames`).
    pub num_frames: i32,
    /// Width (Java `width`).
    pub width: i32,
    /// Height (Java `height`).
    pub height: i32,
    /// Reserved UB[4] (Java `reserved`).
    pub reserved: i32,
    /// Deblocking mode (Java `videoFlagsDeblocking`).
    pub video_flags_deblocking: i32,
    /// Smoothing flag (Java `videoFlagsSmoothing`).
    pub video_flags_smoothing: bool,
    /// Codec id (Java `codecID`).
    pub codec_id: i32,
}

impl DefineVideoStreamTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 60;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineVideoStream";

    /// Codec ids (Java `CODEC_*`).
    pub const CODEC_JPEG: i32 = 1;
    /// Sorenson H.263 codec (Java
    /// `CODEC_SORENSON_H263`).
    pub const CODEC_SORENSON_H263: i32 = 2;
    /// Screen video codec (Java `CODEC_SCREEN_VIDEO`).
    pub const CODEC_SCREEN_VIDEO: i32 = 3;
    /// VP6 codec (Java `CODEC_VP6`).
    pub const CODEC_VP6: i32 = 4;
    /// VP6 alpha codec (Java `CODEC_VP6_ALPHA`).
    pub const CODEC_VP6_ALPHA: i32 = 5;
    /// Screen video v2 codec (Java
    /// `CODEC_SCREEN_VIDEO_V2`).
    pub const CODEC_SCREEN_VIDEO_V2: i32 = 6;
    /// AVC codec (Java `CODEC_AVC`).
    pub const CODEC_AVC: i32 = 7;

    /// Deblocking modes (Java `DEBLOCKING_*`).
    pub const DEBLOCKING_USE_VIDEOPACKET_VALUE: i32 = 0;
    /// Deblocking off (Java `DEBLOCKING_OFF`).
    pub const DEBLOCKING_OFF: i32 = 1;
    /// Deblocking level 1 (Java `DEBLOCKING_LEVEL1`).
    pub const DEBLOCKING_LEVEL1: i32 = 2;
    /// Deblocking level 2 (Java `DEBLOCKING_LEVEL2`).
    pub const DEBLOCKING_LEVEL2: i32 = 3;
    /// Deblocking level 3 (Java `DEBLOCKING_LEVEL3`).
    pub const DEBLOCKING_LEVEL3: i32 = 4;
    /// Deblocking level 4 (Java `DEBLOCKING_LEVEL4`).
    pub const DEBLOCKING_LEVEL4: i32 = 5;
    /// Deblocking reserved 1 (Java
    /// `DEBLOCKING_RESERVED1`).
    pub const DEBLOCKING_RESERVED1: i32 = 6;
    /// Deblocking reserved 2 (Java
    /// `DEBLOCKING_RESERVED2`).
    pub const DEBLOCKING_RESERVED2: i32 = 7;

    /// Fresh tag (Java `(SWF)` constructor; field
    /// defaults are zero).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            num_frames: 0,
            width: 0,
            height: 0,
            reserved: 0,
            video_flags_deblocking: 0,
            video_flags_smoothing: false,
            codec_id: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let num_frames = sis.read_ui16()?;
        let width = sis.read_ui16()?;
        let height = sis.read_ui16()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) casts of the UB field longs"
        )]
        let reserved = sis.read_ub(4)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB field long"
        )]
        let video_flags_deblocking = sis.read_ub(3)? as i32;
        let video_flags_smoothing = sis.read_ub(1)? == 1;
        let codec_id = sis.read_ui8()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            num_frames,
            width,
            height,
            reserved,
            video_flags_deblocking,
            video_flags_smoothing,
            codec_id,
        })
    }
}

impl Default for DefineVideoStreamTag {
    fn default() -> Self {
        Self::new()
    }
}
