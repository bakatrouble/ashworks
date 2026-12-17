// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.UnknownTag`
//! (fallback for unported/unrecognized tag ids;
//! `readData` captures the whole remaining payload
//! as `unknownData` upstream).

use std::collections::HashMap;

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::tag::Tag;
use super::tag_stub::TagStub;

/// Unknown tag (Java `UnknownTag`).
#[derive(Debug, Clone)]
pub struct UnknownTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Captured payload (Java `unknownData`).
    pub unknown_data: Option<ByteArrayRange>,
}

impl UnknownTag {
    /// Tag name (Java constructor name).
    pub const NAME: &str = "Unknown";

    /// Fresh tag (Java `(SWF, id)` constructor).
    #[must_use]
    pub fn new(id: i32) -> Self {
        Self {
            tag: Tag::new(id, Self::NAME, None),
            unknown_data: None,
        }
    }

    /// From an unresolved stub (Java `(sis, id,
    /// data)` constructor: `readData` reads the
    /// remaining payload stream into `unknownData`).
    #[must_use]
    pub fn from_stub(stub: &TagStub) -> Self {
        Self {
            tag: Tag::new(stub.tag.id, Self::NAME, stub.tag.original_range.clone()),
            unknown_data: stub.payload_range(),
        }
    }

    /// Payload bytes (Java `getData` writes
    /// `unknownData`; empty when absent — Java
    /// would dereference it).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.unknown_data
            .as_ref()
            .map_or_else(Vec::new, ByteArrayRange::get_range_data)
    }

    /// Name properties (Java `getNameProperties`:
    /// base + `tid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut props = self.tag.get_name_properties();
        props.insert("tid".to_string(), self.tag.id.to_string());
        props
    }

    /// Display name (Java inherited `getName`).
    #[must_use]
    pub fn get_name(&self) -> String {
        super::tag::format_tag_name(&self.tag.tag_name, &self.get_name_properties())
    }
}
