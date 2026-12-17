// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.SerialNumberTag`
//! (SWF <7 variant of id 41; serialization deferred
//! with the reflective tag machinery).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// SerialNumber tag (Java `SerialNumberTag`).
#[derive(Debug, Clone)]
pub struct SerialNumberTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Serial number string (Java `serialNumber`,
    /// default `""`).
    pub serial_number: String,
}

impl SerialNumberTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 41;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SerialNumber";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            serial_number: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let serial_number = sis.read_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            serial_number,
        })
    }
}

impl Default for SerialNumberTag {
    fn default() -> Self {
        Self::new()
    }
}
