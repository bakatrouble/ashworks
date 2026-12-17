// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.PackedBinaryData`.
//!
//! Documented deviations: the Java `swf` /
//! `parent` back-references are not modeled (the
//! port defers SWF back-refs globally, see the
//! `Tag` census row), so parent-chain naming /
//! top-level queries and modified propagation to
//! the parent are deferred; the sub-chain
//! `unpack` / `pack` / `detectPacker` core ports.

use std::rc::Rc;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::packers::packer::{Packer, PackerKind, available_packers};
use crate::flash::swf_header::SWF_SIGNATURES;

/// Data packed with a packer (Java
/// `PackedBinaryData`).
#[derive(Debug, Clone)]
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
}

impl PackedBinaryData {
    /// Fresh packed data (Java `(SWF, parent,
    /// data)` constructor without the back-refs).
    #[must_use]
    pub fn new(data: ByteArrayRange) -> Self {
        Self {
            modified: false,
            data,
            sub: None,
            used_packer: None,
            packer_key: None,
        }
    }

    /// Unpacks one level (Java `unpack`,
    /// PackedBinaryData.java:61-74).
    pub fn unpack(&mut self, packer: PackerKind, key: Option<String>) -> bool {
        let Some(decrypted) = packer.decrypt(&self.data.get_range_data(), key.as_deref()) else {
            return false;
        };
        self.sub = Some(Box::new(Self::new(ByteArrayRange::new(Rc::from(
            decrypted,
        )))));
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
    /// propagation branch is deferred with the
    /// back-ref).
    pub fn set_modified(&mut self, value: bool) {
        self.modified = value;
        if !value && let Some(sub) = &mut self.sub {
            sub.set_modified(false);
        }
    }

    /// Modified flag (Java `isModified`).
    #[must_use]
    pub const fn is_modified(&self) -> bool {
        self.modified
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
        self.set_data_bytes(ByteArrayRange::new(Rc::from(encrypted)));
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
