// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags.TagStub`
//! plus the `SWFInputStream.readTag` header parse
//! (unresolved form): reads one tag header, clamps
//! the length to the available bytes, skips the
//! payload in the main stream and yields the stub.
//!
//! Documented deferrals: tag resolution
//! (`resolveTag` into the 175 concrete classes)
//! and the limited-streams' dump tree. The `tcl`
//! name property lands FLEX-218 tags2 slice 4
//! (`get_name_properties_with_version` over the
//! `tag_type_info` known-class registry; the
//! version-less form keeps upstream's `tid` only
//! because Java reads `getSwf().version`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::tag::{Tag, format_tag_name};

/// End tag id (Java `EndTag.ID`).
pub const END_TAG_ID: i32 = 0;

/// Unresolved tag holding raw bytes (Java
/// `TagStub`). The Java `dataStream` (a stream
/// limited to the tag payload) ports as the
/// payload window `data_offset..data_offset +
/// data_length` into the shared array.
#[derive(Debug, Clone)]
pub struct TagStub {
    /// Base tag data (Java superclass state).
    pub tag: Tag,
    /// Payload offset in the shared array (Java
    /// limited stream start).
    pub data_offset: usize,
    /// Payload length (Java limited stream length).
    pub data_length: usize,
}

impl TagStub {
    /// Constructs a stub (Java constructor).
    #[must_use]
    pub const fn new(tag: Tag, data_offset: usize, data_length: usize) -> Self {
        Self {
            tag,
            data_offset,
            data_length,
        }
    }

    /// Payload window as a range sharing the array
    /// (the bytes after the tag header).
    #[must_use]
    pub fn payload_range(&self) -> Option<ByteArrayRange> {
        let range = self.tag.original_range.as_ref()?;
        let header_len =
            usize::try_from(range.get_length() - self.tag.get_original_data_length()).unwrap_or(0);
        Some(range.get_sub_range(header_len, self.data_length))
    }

    /// Payload stream over the shared array (Java
    /// `getDataStream`).
    #[must_use]
    pub fn data_stream<'a>(&self, data: &'a [u8]) -> SwfInputStream<'a> {
        let end = self.data_offset.saturating_add(self.data_length);
        let slice = data
            .get(self.data_offset..end.min(data.len()))
            .unwrap_or(&[]);
        SwfInputStream::new(slice)
    }

    /// Original payload bytes (Java `getData`
    /// writes `getOriginalData` for stubs).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.tag.get_original_data().unwrap_or_default()
    }

    /// Name properties (Java `getNameProperties`:
    /// base + `tid`; the `tcl` class-name entry
    /// needs the SWF version — see
    /// `get_name_properties_with_version`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut props = self.tag.get_name_properties();
        props.insert("tid".to_string(), self.tag.id.to_string());
        props
    }

    /// Name properties at an SWF version (Java
    /// `getNameProperties`, TagStub.java:81-96:
    /// base + `tcl` known-class name when the id
    /// is registered + `tid`).
    #[must_use]
    pub fn get_name_properties_with_version(&self, version: i32) -> HashMap<String, String> {
        let mut props = self.tag.get_name_properties();
        if let Some(name) = Tag::get_known_tag_class_name(self.tag.id, version) {
            props.insert("tcl".to_string(), name.to_string());
        }
        props.insert("tid".to_string(), self.tag.id.to_string());
        props
    }

    /// Display name (Java inherited `getName` over
    /// the stub properties).
    #[must_use]
    pub fn get_name(&self) -> String {
        format_tag_name(&self.tag.tag_name, &self.get_name_properties())
    }
}

/// Remaining-payload window after a constructor
/// consumed `consumed` payload bytes (Java
/// `sis.readByteRangeEx(sis.available(), …)` over
/// the payload stream; the header length is
/// derived from the total range length).
pub(crate) fn remaining_payload_range(
    data: &ByteArrayRange,
    consumed: i64,
    available: i64,
) -> ByteArrayRange {
    let payload_total = consumed + available;
    let header_len = data.get_length() - i32::try_from(payload_total).unwrap_or(i32::MAX);
    data.get_sub_range(
        usize::try_from(i64::from(header_len) + consumed).unwrap_or(0),
        usize::try_from(available).unwrap_or(0),
    )
}

/// Reads one unresolved tag (Java
/// `SWFInputStream.readTag` with `resolve=false`):
/// header word, optional UI32 long length, length
/// clamped to available bytes, payload skipped in
/// the main stream.
pub fn read_tag_stub(
    data: &Arc<[u8]>,
    stream: &mut SwfInputStream<'_>,
) -> Result<TagStub, EndOfStreamException> {
    let pos = stream.get_pos();
    let tag_id_tag_length = stream.read_ui16()?;
    let tag_id = tag_id_tag_length >> 6;
    let mut tag_length = i64::from(tag_id_tag_length & 0x003f);
    let mut read_long = false;
    if tag_length == 0x3f {
        tag_length = stream.read_ui32()?;
        read_long = true;
    }
    let header_length: i64 = if read_long { 6 } else { 2 };
    let available = stream.available();
    if tag_length > available {
        tag_length = available;
    }
    let range = ByteArrayRange::range(
        data.clone(),
        usize::try_from(pos).unwrap_or(0),
        usize::try_from(tag_length + header_length).unwrap_or(0),
    );
    stream.skip_bytes(tag_length);
    let mut tag = Tag::new(tag_id, "Unresolved", Some(range));
    tag.force_write_as_long = read_long;
    Ok(TagStub::new(
        tag,
        usize::try_from(pos + header_length).unwrap_or(0),
        usize::try_from(tag_length).unwrap_or(0),
    ))
}
