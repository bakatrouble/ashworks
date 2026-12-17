// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DebugIDTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// DebugID tag (Java `DebugIDTag`).
#[derive(Debug, Clone)]
pub struct DebugIdTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Debug id bytes (Java `debugId`, 16 bytes).
    pub debug_id: Vec<u8>,
}

impl DebugIdTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 63;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DebugID";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `debugId = new byte[16]`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            debug_id: vec![0; 16],
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let debug_id = sis.read_bytes_ex(16)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            debug_id,
        })
    }
}

impl Default for DebugIdTag {
    fn default() -> Self {
        Self::new()
    }
}
