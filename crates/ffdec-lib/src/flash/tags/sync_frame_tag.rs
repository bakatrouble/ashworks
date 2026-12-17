// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.SyncFrameTag`
//! (empty payload; `readData`/`getData` are no-ops
//! upstream).

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::tag::Tag;

/// SyncFrame tag (Java `SyncFrameTag`).
#[derive(Debug, Clone)]
pub struct SyncFrameTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
}

impl SyncFrameTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 29;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SyncFrame";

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
}

impl Default for SyncFrameTag {
    fn default() -> Self {
        Self::new()
    }
}
