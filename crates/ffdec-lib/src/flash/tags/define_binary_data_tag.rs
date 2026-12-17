// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBinaryDataTag`.
//!
//! Documented deferrals: the packer machinery
//! (`BinaryDataInterface.unpack`, packer
//! detection, embedded-SWF loading) ports with
//! the packer classes; the inner-SWF/sub fields
//! are not modeled yet.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DefineBinaryData tag (Java `DefineBinaryDataTag`).
#[derive(Debug, Clone)]
pub struct DefineBinaryDataTag {
    /// Base tag state (Java `CharacterTag`/`Tag`).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java field `tag` — renamed to
    /// avoid confusion with the base tag state).
    pub character_id: i32,
    /// Reserved UI32 (Java `reserved`).
    pub reserved: i64,
    /// Binary payload (Java `binaryData`).
    pub binary_data: ByteArrayRange,
}

impl DefineBinaryDataTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 87;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineBinaryData";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `CharacterTag`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            reserved: 0,
            binary_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let reserved = sis.read_ui32()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let binary_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            reserved,
            binary_data,
        })
    }

    /// Display name (Java `toString` override in
    /// this tag: `"DefineBinaryData (<chid>)"` —
    /// ported as inherent `display_name` since
    /// `Display` for the wrapper would clash with
    /// the base `Tag` display).
    #[must_use]
    pub fn display_name(&self) -> String {
        format!("DefineBinaryData ({})", self.character_id)
    }
}

impl Default for DefineBinaryDataTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineBinaryDataTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineBinaryDataTag {}

impl CharacterTag for DefineBinaryDataTag {
    fn export_name(&self) -> &Option<String> {
        &self.export_name
    }

    fn export_name_mut(&mut self) -> &mut Option<String> {
        &mut self.export_name
    }

    fn class_names(&self) -> &Vec<String> {
        &self.class_names
    }

    fn class_names_mut(&mut self) -> &mut Vec<String> {
        &mut self.class_names
    }
}
