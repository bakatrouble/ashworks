// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.SetTabIndexTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// SetTabIndex tag (Java `SetTabIndexTag`).
#[derive(Debug, Clone)]
pub struct SetTabIndexTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Tab index (Java `tabIndex`).
    pub tab_index: i32,
}

impl SetTabIndexTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 66;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SetTabIndex";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            depth: 0,
            tab_index: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let depth = sis.read_ui16()?;
        let tab_index = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            depth,
            tab_index,
        })
    }
}

impl Default for SetTabIndexTag {
    fn default() -> Self {
        Self::new()
    }
}
