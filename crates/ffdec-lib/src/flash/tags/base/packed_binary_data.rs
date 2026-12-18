// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.PackedBinaryData`
//! and the parent-chain naming of
//! `BinaryDataInterface` (Java
//! `tags/base/BinaryDataInterface.java:18-147`,
//! `PackedBinaryData.java:61-264`).
//!
//! Documented deviations: the Java `swf` /
//! `parent` back-references are not modeled (the
//! port defers SWF back-refs globally, see the
//! `Tag` census row). The owned sub-chain
//! records, at `unpack` time, the ancestor
//! packer chain (root-first) and a snapshot of
//! the top-level `DefineBinaryDataTag` naming
//! stems (`BinaryDataRoot`), which is what the
//! Java parent walk reads; the chain methods
//! below compose those exactly as upstream.
//! `getTopLevelBinaryData` ports as
//! `top_level_character_id` (the top-level tag's
//! character id) since there is no parent
//! object. A standalone `PackedBinaryData::new`
//! has neither parent nor root (the Java
//! constructor requires both); its naming falls
//! back to the recorded packer chain alone.
//! Modified propagation upward (Java
//! `parent.setModified(true)`) is approximated
//! by `modified_in_chain` at the tag level.

use std::sync::Arc;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::packers::packer::{Packer, PackerKind, available_packers};
use crate::flash::swf::Swf;
use crate::flash::swf_header::SWF_SIGNATURES;

/// Top-level binary-data naming snapshot (Java
/// the `DefineBinaryDataTag` reached by walking
/// `parent` links: its `getExportFileName`,
/// `getCharacterExportFileName`, `getName` and
/// character id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryDataRoot {
    /// Top-level character id (Java
    /// `getCharacterId`).
    pub character_id: i32,
    /// `CharacterTag.getExportFileName` stem.
    pub export_file_name: String,
    /// `CharacterTag.getCharacterExportFileName`
    /// stem.
    pub character_export_file_name: String,
    /// `Tag.getName` over the character name
    /// properties.
    pub name: String,
}

/// Data packed with a packer (Java
/// `PackedBinaryData`).
#[derive(Debug)]
pub struct PackedBinaryData {
    /// Modified flag (Java `modified`).
    modified: bool,
    /// Payload bytes (Java `data`).
    data: ByteArrayRange,
    /// Nested packed level (Java `sub`).
    sub: Option<Box<PackedBinaryData>>,
    /// Packer that produced `sub` (Java
    /// `usedPacker`).
    used_packer: Option<PackerKind>,
    /// Packer key (Java `packerKey`).
    packer_key: Option<String>,
    /// Ancestor packers root-first: each entry
    /// is the `usedPacker` of one parent level
    /// (Java fields reached via `parent` walks
    /// in the naming methods).
    pub(crate) ancestor_packers: Vec<PackerKind>,
    /// Top-level tag naming snapshot, seeded by
    /// `DefineBinaryDataTag.unpack` (Java the
    /// end of the `parent` chain).
    pub(crate) root: Option<BinaryDataRoot>,
    /// Embedded SWF loaded from this level
    /// (Java `innerSwf`).
    inner_swf: Option<Box<Swf>>,
}

impl Clone for PackedBinaryData {
    /// Clones the chain; the inner-SWF handle is
    /// dropped (Java clones share the reference —
    /// the port has no SWF back-ref graph; same
    /// stance as `DefineBinaryDataTag`).
    fn clone(&self) -> Self {
        Self {
            modified: self.modified,
            data: self.data.clone(),
            sub: self.sub.clone(),
            used_packer: self.used_packer,
            packer_key: self.packer_key.clone(),
            ancestor_packers: self.ancestor_packers.clone(),
            root: self.root.clone(),
            inner_swf: None,
        }
    }
}

impl PackedBinaryData {
    /// Fresh packed data (Java `(SWF, parent,
    /// data)` constructor without the back-refs;
    /// see module doc).
    #[must_use]
    pub fn new(data: ByteArrayRange) -> Self {
        Self {
            modified: false,
            data,
            sub: None,
            used_packer: None,
            packer_key: None,
            ancestor_packers: Vec::new(),
            root: None,
            inner_swf: None,
        }
    }

    /// Seeds the parent-chain naming context
    /// (port plumbing for the owned chain; called
    /// by `DefineBinaryDataTag.unpack`).
    pub(crate) fn seed_parent_chain(
        &mut self,
        root: BinaryDataRoot,
        ancestor_packers: Vec<PackerKind>,
    ) {
        self.root = Some(root);
        self.ancestor_packers = ancestor_packers;
    }

    /// Unpacks one level (Java `unpack`,
    /// PackedBinaryData.java:61-74). The new sub
    /// level inherits this level's ancestor
    /// chain plus `packer` (Java: its `parent`
    /// is this level, whose `usedPacker` is
    /// `packer`).
    pub fn unpack(&mut self, packer: PackerKind, key: Option<String>) -> bool {
        let Some(decrypted) = packer.decrypt(&self.data.get_range_data(), key.as_deref()) else {
            return false;
        };
        let mut sub = Self::new(ByteArrayRange::new(Arc::from(decrypted)));
        let mut ancestors = self.ancestor_packers.clone();
        ancestors.push(packer);
        if let Some(root) = self.root.clone() {
            sub.seed_parent_chain(root, ancestors);
        } else {
            // Standalone chain: no root to seed
            // (see module doc).
            sub.ancestor_packers = ancestors;
        }
        self.sub = Some(Box::new(sub));
        self.used_packer = Some(packer);
        self.packer_key = key;
        true
    }

    /// Nested level (Java `getSub`).
    #[must_use]
    pub fn get_sub(&self) -> Option<&PackedBinaryData> {
        self.sub.as_deref()
    }

    /// Nested level mutably (port extension of
    /// `getSub` for the owned chain).
    pub fn get_sub_mut(&mut self) -> Option<&mut PackedBinaryData> {
        self.sub.as_deref_mut()
    }

    /// Sets modified flag (Java `setModified`,
    /// PackedBinaryData.java:100-109; the parent
    /// propagation branch is approximated by
    /// `modified_in_chain` at the tag level).
    pub fn set_modified(&mut self, value: bool) {
        self.modified = value;
        if !value && let Some(sub) = &mut self.sub {
            sub.set_modified(false);
        }
    }

    /// Modified flag (Java `isModified`, own
    /// level; upward propagation is modeled by
    /// `modified_in_chain`).
    #[must_use]
    pub const fn is_modified(&self) -> bool {
        self.modified
    }

    /// Whether this level or any deeper level
    /// is modified (port approximation of the
    /// Java upward `setModified(true)` parent
    /// propagation, PackedBinaryData.java:104).
    #[must_use]
    pub fn modified_in_chain(&self) -> bool {
        self.modified
            || self
                .sub
                .as_deref()
                .is_some_and(PackedBinaryData::modified_in_chain)
    }

    /// Embedded SWF at this level (Java
    /// `getInnerSwf`, PackedBinaryData.java:179-182).
    #[must_use]
    pub fn get_inner_swf(&self) -> Option<&Swf> {
        self.inner_swf.as_deref()
    }

    /// Sets the embedded SWF (Java `setInnerSwf`,
    /// PackedBinaryData.java:174-176).
    pub fn set_inner_swf(&mut self, inner_swf: Option<Box<Swf>>) {
        self.inner_swf = inner_swf;
    }

    /// Whether the payload is an SWF (Java
    /// `isSwfData`, PackedBinaryData.java:117-129).
    #[must_use]
    pub fn is_swf_data(&self) -> bool {
        is_swf_signature_data(&self.data.get_range_data())
    }

    /// Packer that produced the sub level (Java
    /// `getUsedPacker`).
    #[must_use]
    pub const fn get_used_packer(&self) -> Option<PackerKind> {
        self.used_packer
    }

    /// First suitable packer (Java `detectPacker`,
    /// PackedBinaryData.java:137-144).
    pub fn detect_packer(&mut self) {
        let data = self.data.get_range_data();
        for packer in available_packers() {
            if packer.suitable_for_data(&data) == Some(true) {
                self.used_packer = Some(packer);
                break;
            }
        }
    }

    /// Payload bytes (Java `getDataBytes`).
    #[must_use]
    pub const fn get_data_bytes(&self) -> &ByteArrayRange {
        &self.data
    }

    /// Replaces payload bytes and marks modified
    /// (Java `setDataBytes`, PackedBinaryData.java:152-155).
    pub fn set_data_bytes(&mut self, data: ByteArrayRange) {
        self.data = data;
        self.set_modified(true);
    }

    /// Re-packs the sub level into this payload
    /// (Java `pack`, PackedBinaryData.java:158-172;
    /// unlike the tag variant it does not recurse
    /// into `sub.pack()` first).
    pub fn pack(&mut self) -> bool {
        let Some(sub) = &self.sub else {
            return false;
        };
        let Some(packer) = self.used_packer else {
            return false;
        };
        let Some(encrypted) =
            packer.encrypt(&sub.data.get_range_data(), self.packer_key.as_deref())
        else {
            return false;
        };
        self.set_data_bytes(ByteArrayRange::new(Arc::from(encrypted)));
        true
    }

    /// Packer key (Java `getPackerKey`).
    #[must_use]
    pub fn get_packer_key(&self) -> Option<&str> {
        self.packer_key.as_deref()
    }
}

/// SWF signature test shared with
/// `DefineBinaryDataTag::is_swf_data` (Java
/// `SWF.swfSignatures` membership over the first
/// three bytes, length gate > 8).
#[must_use]
pub fn is_swf_signature_data(data: &[u8]) -> bool {
    if data.len() > 8 {
        let signature = String::from_utf8_lossy(&data[..3]);
        return SWF_SIGNATURES.contains(&signature.as_ref());
    }
    false
}
