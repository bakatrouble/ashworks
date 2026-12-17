// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineExternalGradient`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::tag::Tag;

/// DefineExternalGradient GFX tag (Java
/// `DefineExternalGradient`).
#[derive(Debug, Clone)]
pub struct DefineExternalGradient {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Gradient id (Java `gradientId`).
    pub gradient_id: i32,
    /// Bitmaps format (Java `bitmapsFormat`).
    pub bitmaps_format: i32,
    /// Gradient size (Java `gradientSize`).
    pub gradient_size: i32,
    /// File name (Java `fileName`, netstring).
    pub file_name: String,
}

impl DefineExternalGradient {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1003;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineExternalGradient";
    /// Default bitmap format (Java
    /// `BITMAP_FORMAT_DEFAULT`).
    pub const BITMAP_FORMAT_DEFAULT: i32 = 0;
    /// TGA bitmap format (Java `BITMAP_FORMAT_TGA`).
    pub const BITMAP_FORMAT_TGA: i32 = 1;
    /// DDS bitmap format (Java `BITMAP_FORMAT_DDS`).
    pub const BITMAP_FORMAT_DDS: i32 = 2;

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            gradient_id: 0,
            bitmaps_format: 0,
            gradient_size: 0,
            file_name: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let gradient_id = sis.read_ui16()?;
        let bitmaps_format = sis.read_ui16()?;
        let gradient_size = sis.read_ui16()?;
        let file_name = sis.read_net_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            gradient_id,
            bitmaps_format,
            gradient_size,
            file_name,
        })
    }
}

impl Default for DefineExternalGradient {
    fn default() -> Self {
        Self::new()
    }
}
