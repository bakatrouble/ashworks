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

#[cfg(test)]
mod tests {
    use super::export_binary_data;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;
    use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

    fn tag(id: i32, bytes: &[u8]) -> DefineBinaryDataTag {
        let mut t = DefineBinaryDataTag::new();
        t.character_id = id;
        t.binary_data = ByteArrayRange::new(bytes.into());
        t
    }

    #[test]
    fn plain_payload_uses_bin_extension() {
        let t = tag(7, b"\x01\x02\x03");
        let out = export_binary_data(&[&t], false);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_name, "7.bin");
        assert_eq!(out[0].data, vec![1, 2, 3]);
    }

    #[test]
    fn swf_payload_uses_swf_extension() {
        let t = tag(9, b"FWS\x09rest");
        let out = export_binary_data(&[&t], false);
        assert_eq!(out[0].file_name, "9.swf");
    }

    #[test]
    fn class_names_only_replaces_main_file() {
        let mut t = tag(3, b"data");
        t.class_names = vec!["com.example.Alpha".into(), "com.example.Beta".into()];
        let out = export_binary_data(&[&t], true);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].file_name, "com.example.Alpha.bin");
        assert_eq!(out[1].file_name, "com.example.Beta.bin");
        // Without the flag the single-class suffix rule applies
        // only at exactly one class name (here: none, id only).
        let out = export_binary_data(&[&t], false);
        assert_eq!(out[0].file_name, "3.bin");
    }
}
