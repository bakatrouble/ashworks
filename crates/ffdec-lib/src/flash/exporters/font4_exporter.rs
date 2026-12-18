// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Font4Exporter.java` (CFF mode,
//! `flash/exporters/Font4Exporter.java:130-143`):
//! the embedded CFF payload (`fontData`) is
//! written verbatim to a `.cff` file. Tags
//! without embedded font data produce no file
//! (Font4Exporter.java:76-78). Per the FLEX-260
//! decision the bare CFF is the deliverable
//! (Flex `embedAsCFF="true"` consumes it
//! directly); no OTF wrapping.

use crate::flash::exporters::exported_file::{character_export_file_name, make_file_name};
use crate::flash::tags::define_font4_tag::DefineFont4Tag;

/// Export file name for a Font4 tag (Java
/// `Font4Exporter.java:83`: character export
/// stem — `DefineFont4Tag` does not append the
/// font name like `FontTag` does — plus `.cff`).
#[must_use]
pub fn font4_export_file_name(tag: &DefineFont4Tag) -> String {
    let stem =
        character_export_file_name(tag.font_id, tag.export_name.as_deref(), &tag.class_names);
    make_file_name(&format!("{stem}.cff"))
}

/// CFF payload bytes for one Font4 tag
/// (Java `exportFont`, Font4Exporter.java:138:
/// verbatim `fontData`); `None` when the tag
/// carries no font data.
#[must_use]
pub fn export_font4_cff(tag: &DefineFont4Tag) -> Option<Vec<u8>> {
    if tag.font_flags_has_font_data {
        Some(tag.font_data.get_range_data())
    } else {
        None
    }
}
