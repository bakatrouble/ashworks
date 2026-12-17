// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.ShowFrameTag`
//! (empty payload; `readData`/`getData` are no-ops
//! upstream).

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::tag::Tag;

/// ShowFrame tag (Java `ShowFrameTag`).
#[derive(Debug, Clone)]
pub struct ShowFrameTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
}

impl ShowFrameTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "ShowFrame";

    /// Tag ids that frame timeline logic treats as
    /// nested under a frame (Java
    /// `nestedTagTypeIds`, in declaration order;
    /// the SoundStreamHead entries stay commented
    /// out upstream).
    pub const NESTED_TAG_TYPE_IDS: [i32; 16] = [
        4,  // PlaceObjectTag
        26, // PlaceObject2Tag
        70, // PlaceObject3Tag
        94, // PlaceObject4Tag
        85, // PlaceImagePrivateTag
        5,  // RemoveObjectTag
        28, // RemoveObject2Tag
        43, // FrameLabelTag
        15, // StartSoundTag
        89, // StartSound2Tag
        61, // VideoFrameTag
        19, // SoundStreamBlockTag
        66, // SetTabIndexTag
        49, // GenCommandTag
        3,  // FreeCharacterTag
        29, // SyncFrameTag
    ];

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; `readData` is empty upstream).
    #[must_use]
    pub fn from_data(data: ByteArrayRange) -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
        }
    }

    /// Whether a tag id nests under a frame (Java
    /// static `isNestedTagType`).
    #[must_use]
    pub fn is_nested_tag_type(tag_type_id: i32) -> bool {
        Self::NESTED_TAG_TYPE_IDS.contains(&tag_type_id)
    }
}

impl Default for ShowFrameTag {
    fn default() -> Self {
        Self::new()
    }
}
