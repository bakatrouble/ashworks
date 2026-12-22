// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.VideoFrameTag`
//! (video packet parsing deferred upstream too —
//! `TODO: Parse video packets`).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// VideoFrame tag (Java `VideoFrameTag`).
#[derive(Debug, Clone)]
pub struct VideoFrameTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Stream id (Java `streamID`).
    pub stream_id: i32,
    /// Frame number (Java `frameNum`).
    pub frame_num: i32,
    /// Video data (Java `videoData`).
    pub video_data: ByteArrayRange,
}

impl VideoFrameTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 61;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "VideoFrame";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `videoData = ByteArrayRange.EMPTY`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            stream_id: 0,
            frame_num: 0,
            video_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let stream_id = sis.read_ui16()?;
        let frame_num = sis.read_ui16()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let video_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            stream_id,
            frame_num,
            video_data,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: adds `streamID`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.stream_id);
    }
}

impl Default for VideoFrameTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for VideoFrameTag {
    fn get_character_id(&self) -> i32 {
        self.stream_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.stream_id = character_id;
    }
}

impl CharacterIdTag for VideoFrameTag {}
