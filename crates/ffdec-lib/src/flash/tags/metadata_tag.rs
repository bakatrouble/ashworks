// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.MetadataTag`
//! (Java `readData` swallows `IOException` and
//! leaves the field at its `""` default).

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::Tag;

/// Metadata tag (Java `MetadataTag`).
#[derive(Debug, Clone)]
pub struct MetadataTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// XML metadata string (Java `xmlMetadata`).
    pub xml_metadata: String,
}

impl MetadataTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 77;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "Metadata";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `xmlMetadata = ""`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            xml_metadata: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; read failure leaves `""` like
    /// upstream's catch-and-ignore).
    #[must_use]
    pub fn from_data(sis: &mut SwfInputStream<'_>, data: ByteArrayRange) -> Self {
        let xml_metadata = sis.read_string().unwrap_or_default();
        Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            xml_metadata,
        }
    }
}

impl Default for MetadataTag {
    fn default() -> Self {
        Self::new()
    }
}
