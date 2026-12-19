// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (data core) of
//! `com.jpexs.decompiler.flash.tags.Tag`.
//!
//! Documented deferrals: the `swf`/`timelined`
//! back-references and changed listeners land with
//! the SWF container slice (the port Tag carries no
//! back-reference yet), so the version-taking
//! methods below take the SWF version the Java
//! back-reference would supply; `undo` resolution
//! and export machinery are not ported. Per-tag
//! `getData` writers live in `super::write`;
//! `writeTag` dispatch lands there too.
//! `getNameProperties` returns the base (empty)
//! map like upstream's base implementation;
//! property iteration order is unspecified in the
//! port (`HashMap`), which only matters once
//! subclasses contribute properties.

use std::collections::HashMap;
use std::fmt;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_output_stream::SwfOutputStream;

/// SWF tag (Java abstract `Tag`; data core).
#[expect(
    clippy::struct_excessive_bools,
    reason = "Java Tag state flags are booleans (forceWriteAsLong/modified/imported/importedDeep)"
)]
#[derive(Debug, Clone)]
pub struct Tag {
    /// Tag id (Java `id`).
    pub id: i32,
    /// Force long-form header on write (Java
    /// `forceWriteAsLong`).
    pub force_write_as_long: bool,
    /// Tag name (Java `tagName`).
    pub tag_name: String,
    /// Original bytes incl. header (Java
    /// `originalRange`; `None` for newly built tags).
    pub original_range: Option<ByteArrayRange>,
    /// Remaining unread data (Java `remainingData`).
    pub remaining_data: Option<ByteArrayRange>,
    /// Modified flag (Java `modified`).
    modified: bool,
    /// Imported flag (Java `imported`).
    imported: bool,
    /// Deep-imported flag (Java `importedDeep`).
    imported_deep: bool,
}

impl Tag {
    /// Constructs a tag (Java constructor; the
    /// `swf == null` error has no port equivalent —
    /// see module doc. A tag built without original
    /// data starts modified, as upstream).
    #[must_use]
    pub fn new(id: i32, name: &str, original_range: Option<ByteArrayRange>) -> Self {
        let modified = original_range.is_none();
        Self {
            id,
            force_write_as_long: false,
            tag_name: name.to_string(),
            original_range,
            remaining_data: None,
            modified,
            imported: false,
            imported_deep: false,
        }
    }

    /// Tag name (Java `getTagName`).
    #[must_use]
    pub fn get_tag_name(&self) -> &str {
        &self.tag_name
    }

    /// Name properties (Java `getNameProperties`
    /// base: empty).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        HashMap::new()
    }

    /// Display name with properties (Java
    /// `getName`).
    #[must_use]
    pub fn get_name(&self) -> String {
        format_tag_name(&self.tag_name, &self.get_name_properties())
    }

    /// Export file name (Java `getExportFileName`).
    #[must_use]
    pub fn get_export_file_name(&self) -> &str {
        &self.tag_name
    }

    /// Tag id accessor (Java `getId`).
    #[must_use]
    pub const fn get_id(&self) -> i32 {
        self.id
    }

    /// Sets imported flags (Java `setImported`).
    pub fn set_imported(&mut self, imported: bool, deep: bool) {
        self.imported = imported;
        self.imported_deep = deep;
    }

    /// Imported flag (Java `isImported`).
    #[must_use]
    pub const fn is_imported(&self) -> bool {
        self.imported
    }

    /// Deep-imported flag (Java `isImportedDeep`).
    #[must_use]
    pub const fn is_imported_deep(&self) -> bool {
        self.imported_deep
    }

    /// Sets original range (Java
    /// `setOriginalRange`).
    pub fn set_original_range(&mut self, original_range: Option<ByteArrayRange>) {
        self.original_range = original_range;
    }

    /// Original tag id from the stored header
    /// (Java private `getOriginalId`; panics on a
    /// range shorter than 2 bytes like Java).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "Java dereferences originalRange unguarded here (NPE/AIOOBE); documented"
    )]
    pub fn get_original_id(&self) -> i32 {
        let range = self
            .original_range
            .as_ref()
            .expect("tag has no original range");
        let word = (i32::from(range.get(0)) & 0xff) | ((i32::from(range.get(1)) & 0xff) << 8);
        word >> 6
    }

    /// Whether the change can be undone (Java
    /// `canUndo`).
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.original_range.is_some() && self.is_modified()
    }

    /// Original inner data without the 2/6-byte
    /// header (Java `getOriginalData`; `None` when
    /// there is no original range, Java `null`).
    #[must_use]
    pub fn get_original_data(&self) -> Option<Vec<u8>> {
        let range = self.original_range.as_ref()?;
        let data_length = usize::try_from(self.get_original_data_length()).unwrap_or(0);
        let pos = usize::try_from(range.get_pos()).unwrap_or(0)
            + usize::try_from(range.get_length()).unwrap_or(0)
            - data_length;
        Some(range.get_array()[pos..pos + data_length].to_vec())
    }

    /// Original data length (Java
    /// `getOriginalDataLength`).
    #[must_use]
    pub fn get_original_data_length(&self) -> i32 {
        let Some(range) = &self.original_range else {
            return 0;
        };
        range.get_length() - if self.is_long_original() { 6 } else { 2 }
    }

    /// Whether the original header used the long
    /// form (Java private `isLongOriginal`).
    fn is_long_original(&self) -> bool {
        let Some(range) = &self.original_range else {
            return false;
        };
        i32::from(range.get_array()[usize::try_from(range.get_pos()).unwrap_or(0)]) & 0x003f == 0x3f
    }

    /// Position in the original stream (Java
    /// `getPos`; -1 without an original range).
    #[must_use]
    pub fn get_pos(&self) -> i64 {
        match &self.original_range {
            Some(range) => i64::from(range.get_pos()),
            None => -1,
        }
    }

    /// Data position (Java `getDataPos`).
    #[must_use]
    pub fn get_data_pos(&self) -> i64 {
        match &self.original_range {
            Some(range) => i64::from(range.get_pos()) + if self.is_long_original() { 6 } else { 2 },
            None => -1,
        }
    }

    /// Sets modified flag (Java `setModified`;
    /// listener notification deferred — see module
    /// doc).
    pub fn set_modified(&mut self, value: bool) {
        self.modified = value;
    }

    /// Modified flag (Java `isModified`).
    #[must_use]
    pub const fn is_modified(&self) -> bool {
        self.modified
    }

    /// Read-only flag (Java `isReadOnly`).
    #[must_use]
    pub const fn is_read_only(&self) -> bool {
        self.is_imported()
    }

    /// Tag header bytes (Java `getHeader`,
    /// Tag.java:520; `version` stands in for the
    /// `swf.version` back-reference); panics never:
    /// header writes cannot fail for valid ids.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "Java wraps IOException in Error here (Tag.java:537); header writes are infallible for in-range ids"
    )]
    pub fn get_header(&self, data_length: i64, version: i32) -> Vec<u8> {
        let mut sos = SwfOutputStream::new(version, "UTF-8");
        let tag_id = self.id;
        let mut tag_id_length = tag_id << 6;
        if data_length <= 62 && !self.force_write_as_long {
            tag_id_length += i32::try_from(data_length).unwrap_or(63);
            sos.write_ui16(tag_id_length)
                .expect("tag header UI16 write");
        } else {
            tag_id_length += 0x3f;
            sos.write_ui16(tag_id_length)
                .expect("tag header UI16 write");
            sos.write_si32(data_length).expect("tag header SI32 write");
        }
        sos.finish()
    }

    /// Raw tag header bytes (Java static
    /// `getTagHeader`, Tag.java:551).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "Java wraps IOException in Error here (Tag.java:563); header writes are infallible for in-range ids"
    )]
    pub fn get_tag_header(
        tag_id_tag_length: i32,
        tag_length: i64,
        write_long: bool,
        version: i32,
    ) -> Vec<u8> {
        let mut sos = SwfOutputStream::new(version, "UTF-8");
        sos.write_ui16(tag_id_tag_length)
            .expect("tag header UI16 write");
        if write_long {
            sos.write_si32(tag_length).expect("tag header SI32 write");
        }
        sos.finish()
    }
}

impl fmt::Display for Tag {
    /// Java `Tag.toString` (= `getName`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.get_name())
    }
}

impl Tag {
    /// Known classes (Java `getKnownClasses`,
    /// Tag.java:322-431; the port's table is a
    /// const instead of the lazy HashMap build —
    /// see `tag_type_info`).
    #[must_use]
    pub const fn get_known_classes() -> &'static [(i32, &'static str, i32, i32)] {
        super::tag_type_info::KNOWN_TAG_CLASS_ROWS
    }

    /// Known class by name (Java
    /// `getKnownClassesByName`, Tag.java:433-441).
    #[must_use]
    pub fn get_known_class_by_name(name: &str) -> Option<super::tag_type_info::TagTypeInfo> {
        super::tag_type_info::known_tag_class_by_name(name)
    }

    /// Tag class name for `id` at `swf_version`
    /// (Java `TagStub.getNameProperties`
    /// selection, TagStub.java:81-96).
    #[must_use]
    pub fn get_known_tag_class_name(id: i32, swf_version: i32) -> Option<&'static str> {
        super::tag_type_info::known_tag_class_name(id, swf_version)
    }
}

/// Java `Tag.getName` property suffix formatting.
pub(crate) fn format_tag_name(tag_name: &str, props: &HashMap<String, String>) -> String {
    if props.is_empty() {
        return tag_name.to_string();
    }
    let parts: Vec<String> = props.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    format!("{tag_name} ({})", parts.join(", "))
}
