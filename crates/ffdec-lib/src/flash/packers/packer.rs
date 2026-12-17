// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.packers.Packer`
//! (Packer.java:18-93): `Boolean` suitability
//! ports as `Option<bool>` (`None` = unknown),
//! stream decrypt/encrypt as slice transforms
//! returning `None` on failure.

use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

use super::harman_air_packer::HarmanAirPacker;
use super::harman_air_packer_with_key::HarmanAirPackerWithKey;
use super::mochi_crypt_packer16_bit::MochiCryptPacker16Bit;
use super::mochi_crypt_packer32_bit::MochiCryptPacker32Bit;

/// Binary-data packer (Java `Packer`).
pub trait Packer {
    /// Suitability for a data tag (Java
    /// `suitableForBinaryData`).
    fn suitable_for_binary_data(&self, data_tag: &DefineBinaryDataTag) -> Option<bool>;

    /// Suitability for raw data (Java
    /// `suitableForData`).
    fn suitable_for_data(&self, data: &[u8]) -> Option<bool>;

    /// Unpacks data (Java `decrypt`).
    fn decrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>>;

    /// Packs data (Java `encrypt`).
    fn encrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>>;

    /// Human-readable name (Java `getName`).
    fn name(&self) -> &'static str;

    /// Unique identifier (Java `getIdentifier`).
    fn identifier(&self) -> &'static str;

    /// Whether a key is used (Java `usesKey`).
    fn uses_key(&self) -> bool;
}

/// Packer identity (Java concrete packer
/// instances; the port stores the kind, as the
/// Java `PACKERS` array holds singletons).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackerKind {
    /// MochiCrypt 16-bit packer.
    MochiCrypt16Bit,
    /// MochiCrypt 32-bit packer.
    MochiCrypt32Bit,
    /// Harman AIR SDK packer.
    HarmanAir,
    /// Harman AIR SDK packer with custom key.
    HarmanAirWithKey,
}

impl Packer for PackerKind {
    fn suitable_for_binary_data(&self, data_tag: &DefineBinaryDataTag) -> Option<bool> {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.suitable_for_binary_data(data_tag),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.suitable_for_binary_data(data_tag),
            Self::HarmanAir => HarmanAirPacker.suitable_for_binary_data(data_tag),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.suitable_for_binary_data(data_tag),
        }
    }

    fn suitable_for_data(&self, data: &[u8]) -> Option<bool> {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.suitable_for_data(data),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.suitable_for_data(data),
            Self::HarmanAir => HarmanAirPacker.suitable_for_data(data),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.suitable_for_data(data),
        }
    }

    fn decrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.decrypt(data, key),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.decrypt(data, key),
            Self::HarmanAir => HarmanAirPacker.decrypt(data, key),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.decrypt(data, key),
        }
    }

    fn encrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.encrypt(data, key),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.encrypt(data, key),
            Self::HarmanAir => HarmanAirPacker.encrypt(data, key),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.encrypt(data, key),
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.name(),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.name(),
            Self::HarmanAir => HarmanAirPacker.name(),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.name(),
        }
    }

    fn identifier(&self) -> &'static str {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.identifier(),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.identifier(),
            Self::HarmanAir => HarmanAirPacker.identifier(),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.identifier(),
        }
    }

    fn uses_key(&self) -> bool {
        match self {
            Self::MochiCrypt16Bit => MochiCryptPacker16Bit.uses_key(),
            Self::MochiCrypt32Bit => MochiCryptPacker32Bit.uses_key(),
            Self::HarmanAir => HarmanAirPacker.uses_key(),
            Self::HarmanAirWithKey => HarmanAirPackerWithKey.uses_key(),
        }
    }
}

/// Available packers in upstream order (Java
/// `DefineBinaryDataTag.PACKERS`,
/// DefineBinaryDataTag.java:81-90).
#[must_use]
pub const fn available_packers() -> [PackerKind; 4] {
    [
        PackerKind::MochiCrypt16Bit,
        PackerKind::MochiCrypt32Bit,
        PackerKind::HarmanAir,
        PackerKind::HarmanAirWithKey,
    ]
}
