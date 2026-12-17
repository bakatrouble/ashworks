// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.SoundStreamBlockTag`
//! (whole payload is the stream sound data).

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// SoundStreamBlock tag (Java `SoundStreamBlockTag`).
#[derive(Debug, Clone)]
pub struct SoundStreamBlockTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Stream sound data (Java `streamSoundData`).
    pub stream_sound_data: ByteArrayRange,
}

impl SoundStreamBlockTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 19;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SoundStreamBlock";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `streamSoundData = ByteArrayRange.EMPTY`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            stream_sound_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor: everything remaining is the
    /// sound data).
    #[must_use]
    pub fn from_data(sis: &mut SwfInputStream<'_>, data: ByteArrayRange) -> Self {
        let available = sis.available();
        let stream_sound_data = remaining_payload_range(&data, 0, available);
        sis.skip_bytes(available);
        Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            stream_sound_data,
        }
    }

    /// Payload bytes (Java `getData` writes
    /// `streamSoundData`).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.stream_sound_data.get_range_data()
    }
}

impl Default for SoundStreamBlockTag {
    fn default() -> Self {
        Self::new()
    }
}
