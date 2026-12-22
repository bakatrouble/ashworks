// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBinaryDataTag`.
//!
//! Documented deviations: the inner SWF's
//! back-reference to this tag (Java
//! `SWF.binaryData`) is not modeled — the level
//! it was loaded from is tracked by
//! `inner_swf_in_sub` instead, and SWF-level
//! modified flags are approximated from tag
//! states (see `swf::save`). Cloning a tag
//! drops the inner-SWF handle.

use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::packers::packer::{Packer, PackerKind, available_packers};
use crate::flash::swf::Swf;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::packed_binary_data::{BinaryDataRoot, PackedBinaryData, is_swf_signature_data};

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;
use crate::flash::swf::save::swf_is_modified;

/// DefineBinaryData tag (Java `DefineBinaryDataTag`).
#[derive(Debug)]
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
    /// Embedded SWF loaded from the payload
    /// (Java `innerSwf`).
    pub inner_swf: Option<Box<Swf>>,
    /// Whether `inner_swf` was loaded from the
    /// packed sub level (Java `SWF.binaryData`
    /// points at the sub in that case; the port
    /// tracks the level instead of the back-ref).
    pub inner_swf_in_sub: bool,
}

impl Clone for DefineBinaryDataTag {
    /// Clones the tag; the inner-SWF handle is
    /// dropped (Java clones share the reference —
    /// the port has no SWF back-ref graph).
    fn clone(&self) -> Self {
        Self {
            tag: self.tag.clone(),
            export_name: self.export_name.clone(),
            class_names: self.class_names.clone(),
            character_id: self.character_id,
            reserved: self.reserved,
            binary_data: self.binary_data.clone(),
            sub: self.sub.clone(),
            used_packer: self.used_packer,
            packer_key: self.packer_key.clone(),
            inner_swf: None,
            inner_swf_in_sub: self.inner_swf_in_sub,
        }
    }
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
            inner_swf: None,
            inner_swf_in_sub: false,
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
            inner_swf: None,
            inner_swf_in_sub: false,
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
        let mut sub = PackedBinaryData::new(ByteArrayRange::new(Arc::from(decrypted)));
        // Seed the parent-chain naming context
        // (Java: the sub's `parent` is this tag).
        sub.seed_parent_chain(self.binary_data_root(), vec![packer]);
        self.sub = Some(Box::new(sub));
        self.used_packer = Some(packer);
        self.packer_key = key;
        true
    }

    /// Top-level naming snapshot for packed
    /// sub levels (Java: this tag as the end of
    /// the `parent` chain).
    fn binary_data_root(&self) -> BinaryDataRoot {
        BinaryDataRoot {
            character_id: self.character_id,
            export_file_name: self.get_export_file_name(),
            character_export_file_name: self.get_character_export_file_name(),
            name: self.get_name(),
        }
    }

    /// Whether the payload is an SWF (Java
    /// `isSwfData`, DefineBinaryDataTag.java:195-208).
    #[must_use]
    pub fn is_swf_data(&self) -> bool {
        is_swf_signature_data(&self.binary_data.get_range_data())
    }

    /// Modified state (Java `isModified`,
    /// DefineBinaryDataTag.java:211-219).
    #[must_use]
    pub fn is_modified(&self) -> bool {
        if self.tag.is_modified() {
            return true;
        }
        // Java upward propagation: a modified
        // packed sub level marks this tag via
        // `parent.setModified(true)`
        // (PackedBinaryData.java:104); the owned
        // chain approximates it recursively.
        if self
            .sub
            .as_deref()
            .is_some_and(PackedBinaryData::modified_in_chain)
        {
            return true;
        }
        match &self.inner_swf {
            Some(inner) => swf_is_modified(inner),
            None => false,
        }
    }

    /// Embedded SWF (Java `getInnerSwf`).
    #[must_use]
    pub fn get_inner_swf(&self) -> Option<&Swf> {
        self.inner_swf.as_deref()
    }

    /// Sets the embedded SWF (Java
    /// `setInnerSwf`).
    pub fn set_inner_swf(&mut self, inner_swf: Option<Box<Swf>>) {
        self.inner_swf = inner_swf;
    }

    /// Loads an SWF embedded in the payload
    /// (Java `loadEmbeddedSwf`,
    /// DefineBinaryDataTag.java:135-159): detects
    /// and unpacks one packer level when a packer
    /// applies, then parses the (possibly
    /// unpacked) bytes; parse failure leaves no
    /// inner SWF, as upstream. The per-SWF
    /// charset configuration is UTF-8 in the port.
    pub fn load_embedded_swf(&mut self) {
        self.detect_packer();
        let mut from_sub = false;
        if let Some(packer) = self.used_packer
            && self.unpack(packer, self.packer_key.clone())
        {
            from_sub = true;
        }
        let bytes = if from_sub {
            self.sub
                .as_deref()
                .map(|sub| sub.get_data_bytes().get_range_data())
        } else {
            Some(self.binary_data.get_range_data())
        };
        let Some(bytes) = bytes else {
            return;
        };
        // Inner loads inherit the caller's scheduling and never
        // spawn their own tag-resolution pool (the
        // outer pool, when present, already parallelizes this
        // tag against its siblings; a sequential caller stays
        // sequential). Results are identical either way.
        if let Ok(swf) = Swf::from_bytes_with_threads(&bytes, 1) {
            self.inner_swf = Some(Box::new(swf));
            self.inner_swf_in_sub = from_sub;
        }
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
        self.set_data_bytes(ByteArrayRange::new(Arc::from(encrypted)));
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
