// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.PathsArePostScriptTag`
//! (empty payload; `readData`/`getData` are no-ops
//! upstream).

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::tag::Tag;

/// PathsArePostScript tag (Java
/// `PathsArePostScriptTag`).
#[derive(Debug, Clone)]
pub struct PathsArePostScriptTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
}

impl PathsArePostScriptTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 25;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PathsArePostScript";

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

impl Default for PathsArePostScriptTag {
    fn default() -> Self {
        Self::new()
    }
}
