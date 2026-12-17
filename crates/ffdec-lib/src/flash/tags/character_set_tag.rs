// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.CharacterSetTag`
//! (serialization deferred with the reflective tag
//! machinery).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// CharacterSet tag (Java `CharacterSetTag`).
#[derive(Debug, Clone)]
pub struct CharacterSetTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Shift-JIS encoding flag (Java `shiftJIS`).
    pub shift_jis: i32,
    /// Mac Roman encoding flag (Java `macRoman`).
    pub mac_roman: i32,
}

impl CharacterSetTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 51;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "CharacterSet";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            shift_jis: 0,
            mac_roman: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let shift_jis = sis.read_ui16()?;
        let mac_roman = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            shift_jis,
            mac_roman,
        })
    }
}

impl Default for CharacterSetTag {
    fn default() -> Self {
        Self::new()
    }
}
