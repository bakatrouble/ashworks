// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DefineVideoTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// DefineVideo tag (Java `DefineVideoTag`).
#[derive(Debug, Clone)]
pub struct DefineVideoTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Video id (Java `videoId`).
    pub video_id: i32,
    /// Video file name (Java `videoFileName`;
    /// Java null default ports as empty).
    pub video_file_name: String,
}

impl DefineVideoTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 38;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineVideo";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            video_id: 0,
            video_file_name: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let video_id = sis.read_ui16()?;
        let video_file_name = sis.read_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            video_id,
            video_file_name,
        })
    }
}

impl Default for DefineVideoTag {
    fn default() -> Self {
        Self::new()
    }
}
