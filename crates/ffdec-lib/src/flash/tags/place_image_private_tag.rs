// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.PlaceImagePrivateTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::rect::Rect;

use super::tag::Tag;

/// PlaceImagePrivate tag (Java `PlaceImagePrivateTag`).
#[derive(Debug, Clone)]
pub struct PlaceImagePrivateTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Image id (Java `imageId`).
    pub image_id: i32,
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Bounds (Java `bounds`, default `RECT()`).
    pub bounds: Rect,
}

impl PlaceImagePrivateTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 85;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PlaceImagePrivate";

    /// Fresh tag (Java `(SWF)` constructor; field
    /// defaults `imageId = 0`, `depth = 0`,
    /// `bounds = new RECT()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            image_id: 0,
            depth: 0,
            bounds: Rect::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; depth/bounds are
    /// availability-guarded upstream).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let image_id = sis.read_ui16()?;
        let depth = if sis.available() > 0 {
            sis.read_ui16()?
        } else {
            0
        };
        let bounds = if sis.available() > 0 {
            sis.read_rect()?
        } else {
            Rect::default()
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            image_id,
            depth,
            bounds,
        })
    }
}

impl Default for PlaceImagePrivateTag {
    fn default() -> Self {
        Self::new()
    }
}
