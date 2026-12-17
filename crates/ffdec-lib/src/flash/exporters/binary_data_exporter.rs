// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `BinaryDataExporter.java`
//! (`flash/exporters/BinaryDataExporter.java:52-127`).
//!
//! Java writes each `DefineBinaryData` payload to
//! `<characterExportFileName>.bin` (or `.swf` when the payload
//! is an embedded SWF), or — with
//! `as3ExportNamesUseClassNamesOnly` — one file per class name
//! (deleting the main file). Documented substitutions: the
//! inner-SWF test is a signature check (`FWS`/`CWS`/`ZWS`)
//! instead of loading the embedded SWF, and the configuration
//! flag is a parameter. Jar/zip-style binary data falls under
//! the same `.bin` rule in Java.

use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

use super::exported_file::{ExportedFile, character_export_file_name, make_file_name};

/// True when the payload starts with an SWF signature (Java
/// `BinaryDataInterface.getInnerSwf() != null`).
fn has_swf_signature(data: &[u8]) -> bool {
    data.len() >= 3 && matches!(&data[..3], b"FWS" | b"CWS" | b"ZWS")
}

/// Export binary data payloads (Java `exportBinaryData` core,
/// `BinaryDataExporter.java:74-127`): one file per tag, or one
/// file per class name when `use_class_names_only` is set and
/// the tag has class names (the main file is then dropped,
/// mirroring the Java `file.delete()`).
#[must_use]
pub fn export_binary_data(
    tags: &[&DefineBinaryDataTag],
    use_class_names_only: bool,
) -> Vec<ExportedFile> {
    let mut ret = Vec::new();
    for tag in tags {
        let data = tag.binary_data.get_range_data();
        let ext = if has_swf_signature(&data) {
            ".swf"
        } else {
            ".bin"
        };
        if use_class_names_only && !tag.class_names.is_empty() {
            for class_name in &tag.class_names {
                let stem = class_name.clone();
                ret.push(ExportedFile {
                    file_name: make_file_name(&format!("{stem}{ext}")),
                    data: data.clone(),
                });
            }
        } else {
            let stem = character_export_file_name(
                tag.character_id,
                tag.export_name.as_deref(),
                &tag.class_names,
            );
            ret.push(ExportedFile {
                file_name: make_file_name(&format!("{stem}{ext}")),
                data,
            });
        }
    }
    ret
}
