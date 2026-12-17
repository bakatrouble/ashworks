// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.packers.HarmanAirPacker`.

use crate::flash::harman::harman_binary_data_encrypt;
use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

use super::packer::Packer;

/// Harman AIR SDK packer (Java class; keyless).
#[derive(Debug, Clone, Copy, Default)]
pub struct HarmanAirPacker;

impl Packer for HarmanAirPacker {
    fn suitable_for_binary_data(&self, data_tag: &DefineBinaryDataTag) -> Option<bool> {
        if data_tag.binary_data.get_length() < 32 {
            return Some(false);
        }
        None
    }

    fn suitable_for_data(&self, data: &[u8]) -> Option<bool> {
        if data.len() < 32 {
            return Some(false);
        }
        None
    }

    fn decrypt(&self, data: &[u8], _key: Option<&str>) -> Option<Vec<u8>> {
        harman_binary_data_encrypt::decrypt(data, None)
    }

    fn encrypt(&self, data: &[u8], _key: Option<&str>) -> Option<Vec<u8>> {
        harman_binary_data_encrypt::encrypt(data, None)
    }

    fn name(&self) -> &'static str {
        "Harman AIR SDK"
    }

    fn identifier(&self) -> &'static str {
        "harmanair"
    }

    fn uses_key(&self) -> bool {
        false
    }
}
