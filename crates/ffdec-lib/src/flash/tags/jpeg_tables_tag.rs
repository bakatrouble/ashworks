// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.JPEGTablesTag`.

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// JPEGTables tag (Java `JPEGTablesTag`).
#[derive(Debug, Clone)]
pub struct JpegTablesTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// JPEG data (Java `jpegData`).
    pub jpeg_data: ByteArrayRange,
}

impl JpegTablesTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 8;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "JPEGTables";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `jpegData = ByteArrayRange.EMPTY`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            jpeg_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor: `readData` takes the remaining
    /// stream as `jpegData`).
    #[must_use]
    pub fn from_data(sis: &mut SwfInputStream<'_>, data: ByteArrayRange) -> Self {
        let available = sis.available();
        let header_len = data.get_length() - i32::try_from(available).unwrap_or(i32::MAX);
        let jpeg_data = if header_len >= 0 {
            data.get_sub_range(
                usize::try_from(header_len).unwrap_or(0),
                usize::try_from(available).unwrap_or(0),
            )
        } else {
            ByteArrayRange::empty()
        };
        sis.skip_bytes(available);
        Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            jpeg_data,
        }
    }

    /// Payload bytes (Java `getData` writes
    /// `jpegData`).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.jpeg_data.get_range_data()
    }
}

impl Default for JpegTablesTag {
    fn default() -> Self {
        Self::new()
    }
}
