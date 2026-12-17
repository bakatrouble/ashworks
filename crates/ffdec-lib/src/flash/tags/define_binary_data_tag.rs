// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBinaryDataTag`.
//!
//! Documented deferrals: embedded-SWF loading
//! (`loadEmbeddedSwf`) and `SWF.
//! saveNestedDefineBinaryData` need the inner-SWF
//! back-reference graph (the port defers SWF
//! back-refs and SWF-level modified flags
//! globally); the packer machinery core
//! (`unpack` / `pack` / `detectPacker`) ports.

use std::rc::Rc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::packers::packer::{Packer, PackerKind, available_packers};
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::packed_binary_data::{PackedBinaryData, is_swf_signature_data};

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
    /// Unpacked nested level (Java `sub`).
    pub sub: Option<Box<PackedBinaryData>>,
    /// Packer that produced `sub` (Java
    /// `usedPacker`).
    pub used_packer: Option<PackerKind>,
    /// Packer key (Java `packerKey`).
    pub packer_key: Option<String>,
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
            sub: None,
            used_packer: None,
            packer_key: None,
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
            sub: None,
            used_packer: None,
            packer_key: None,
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

    /// Nested packed level (Java `getSub`,
    /// DefineBinaryDataTag.java:108-110).
    #[must_use]
    pub fn get_sub(&self) -> Option<&PackedBinaryData> {
        self.sub.as_deref()
    }

    /// Unpacks one level (Java `unpack`,
    /// DefineBinaryDataTag.java:113-126).
    pub fn unpack(&mut self, packer: PackerKind, key: Option<String>) -> bool {
        let Some(decrypted) = packer.decrypt(&self.binary_data.get_range_data(), key.as_deref())
        else {
            return false;
        };
        self.sub = Some(Box::new(PackedBinaryData::new(ByteArrayRange::new(
            Rc::from(decrypted),
        ))));
        self.used_packer = Some(packer);
        self.packer_key = key;
        true
    }

    /// Whether the payload is an SWF (Java
    /// `isSwfData`, DefineBinaryDataTag.java:195-208).
    #[must_use]
    pub fn is_swf_data(&self) -> bool {
        is_swf_signature_data(&self.binary_data.get_range_data())
    }

    /// Modified state (Java `isModified`,
    /// DefineBinaryDataTag.java:211-219; the
    /// inner-SWF branch is deferred with the
    /// back-ref graph).
    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.tag.is_modified()
    }

    /// Packer that produced the sub level (Java
    /// `getUsedPacker`).
    #[must_use]
    pub const fn get_used_packer(&self) -> Option<PackerKind> {
        self.used_packer
    }

    /// Replaces payload bytes (Java
    /// `setDataBytes`, DefineBinaryDataTag.java:227-229;
    /// upstream does not mark modified here).
    pub fn set_data_bytes(&mut self, data: ByteArrayRange) {
        self.binary_data = data;
    }

    /// Payload bytes (Java `getDataBytes`).
    #[must_use]
    pub const fn get_data_bytes(&self) -> &ByteArrayRange {
        &self.binary_data
    }

    /// First suitable packer (Java `detectPacker`,
    /// DefineBinaryDataTag.java:185-192).
    pub fn detect_packer(&mut self) {
        for packer in available_packers() {
            if packer.suitable_for_binary_data(self) == Some(true) {
                self.used_packer = Some(packer);
                break;
            }
        }
    }

    /// Re-packs the sub level (Java `pack`,
    /// DefineBinaryDataTag.java:237-252): the sub
    /// level re-packs first, then this payload is
    /// re-encrypted from the sub bytes.
    pub fn pack(&mut self) -> bool {
        let Some(sub) = &mut self.sub else {
            return false;
        };
        sub.pack();
        let Some(packer) = self.used_packer else {
            return false;
        };
        let Some(encrypted) = packer.encrypt(
            &sub.get_data_bytes().get_range_data(),
            self.packer_key.as_deref(),
        ) else {
            return false;
        };
        self.set_data_bytes(ByteArrayRange::new(Rc::from(encrypted)));
        true
    }

    /// Sets modified flag (Java `setModified`,
    /// DefineBinaryDataTag.java:280-287).
    pub fn set_modified(&mut self, value: bool) {
        self.tag.set_modified(value);
        if !value && let Some(sub) = &mut self.sub {
            sub.set_modified(false);
        }
    }

    /// Packer key (Java `getPackerKey`).
    #[must_use]
    pub fn get_packer_key(&self) -> Option<&str> {
        self.packer_key.as_deref()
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
