// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.SetBackgroundColorTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::rgb::Rgb;

use super::tag::Tag;

/// SetBackgroundColor tag (Java
/// `SetBackgroundColorTag`).
#[derive(Debug, Clone)]
pub struct SetBackgroundColorTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Background color (Java `backgroundColor`).
    pub background_color: Rgb,
}

impl SetBackgroundColorTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 9;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SetBackgroundColor";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `backgroundColor = new RGB()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            background_color: Rgb::default(),
        }
    }

    /// Fresh tag with color (Java `(SWF, RGB)`
    /// constructor).
    #[must_use]
    pub fn with_color(background_color: Rgb) -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            background_color,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let background_color = sis.read_rgb()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            background_color,
        })
    }
}

impl Default for SetBackgroundColorTag {
    fn default() -> Self {
        Self::new()
    }
}
