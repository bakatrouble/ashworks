// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineGradientMap`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::tag::Tag;

/// DefineGradientMap GFX tag (Java `DefineGradientMap`).
#[derive(Debug, Clone)]
pub struct DefineGradientMap {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Gradient indices (Java `indices`, UI16 list).
    pub indices: Vec<i32>,
}

impl DefineGradientMap {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1004;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineGradientMap";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            indices: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let num_gradients = sis.read_ui16()?;
        let mut indices: Vec<i32> = Vec::new();
        for _ in 0..num_gradients.max(0) {
            indices.push(sis.read_ui16()?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            indices,
        })
    }
}

impl Default for DefineGradientMap {
    fn default() -> Self {
        Self::new()
    }
}
