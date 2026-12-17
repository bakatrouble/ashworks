// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.FontRefTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// FontRef tag (Java `FontRefTag`).
#[derive(Debug, Clone)]
pub struct FontRefTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Font file name (Java `fontFileName`).
    pub font_file_name: String,
}

impl FontRefTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 52;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "FontRef";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            font_id: 0,
            font_file_name: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let font_file_name = sis.read_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            font_file_name,
        })
    }
}

impl Default for FontRefTag {
    fn default() -> Self {
        Self::new()
    }
}
