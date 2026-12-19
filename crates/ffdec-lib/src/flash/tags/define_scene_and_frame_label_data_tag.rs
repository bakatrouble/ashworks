// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DefineSceneAndFrameLabelDataTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// DefineSceneAndFrameLabelData tag (Java
/// `DefineSceneAndFrameLabelDataTag`).
#[derive(Debug, Clone)]
pub struct DefineSceneAndFrameLabelDataTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Scene offsets (Java `sceneOffsets`).
    pub scene_offsets: Vec<i64>,
    /// Scene names (Java `sceneNames`).
    pub scene_names: Vec<String>,
    /// Frame numbers (Java `frameNums`).
    pub frame_nums: Vec<i64>,
    /// Frame names (Java `frameNames`).
    pub frame_names: Vec<String>,
}

impl DefineSceneAndFrameLabelDataTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 86;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineSceneAndFrameLabelData";

    /// Fresh tag (Java `(SWF)` constructor: empty
    /// arrays).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            scene_offsets: Vec::new(),
            scene_names: Vec::new(),
            frame_nums: Vec::new(),
            frame_names: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; counts are EncodedU32 cast to
    /// Java `int`).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the EncodedU32 count"
        )]
        let scene_count = sis.read_encoded_u32()? as i32;
        let mut scene_offsets: Vec<i64> = Vec::new();
        let mut scene_names: Vec<String> = Vec::new();
        for _ in 0..scene_count {
            scene_offsets.push(sis.read_encoded_u32()?);
            scene_names.push(sis.read_string()?);
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the EncodedU32 count"
        )]
        let frame_label_count = sis.read_encoded_u32()? as i32;
        let mut frame_nums: Vec<i64> = Vec::new();
        let mut frame_names: Vec<String> = Vec::new();
        for _ in 0..frame_label_count {
            frame_nums.push(sis.read_encoded_u32()?);
            frame_names.push(sis.read_string()?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            scene_offsets,
            scene_names,
            frame_nums,
            frame_names,
        })
    }
}

impl Default for DefineSceneAndFrameLabelDataTag {
    fn default() -> Self {
        Self::new()
    }
}
