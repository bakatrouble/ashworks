// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.EndTag`
//! (empty payload; `readData`/`getData` are no-ops
//! upstream).

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::tag::Tag;

/// End tag (Java `EndTag`).
#[derive(Debug, Clone)]
pub struct EndTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
}

impl EndTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 0;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "End";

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

impl Default for EndTag {
    fn default() -> Self {
        Self::new()
    }
}
