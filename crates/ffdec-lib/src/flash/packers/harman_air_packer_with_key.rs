// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.packers.HarmanAirPackerWithKey`.

use crate::flash::harman::harman_binary_data_encrypt;
use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

use super::packer::Packer;

/// Harman AIR SDK packer with custom key
/// (Java class).
#[derive(Debug, Clone, Copy, Default)]
pub struct HarmanAirPackerWithKey;

impl Packer for HarmanAirPackerWithKey {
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

    fn decrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
        harman_binary_data_encrypt::decrypt(data, key)
    }

    fn encrypt(&self, data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
        harman_binary_data_encrypt::encrypt(data, key)
    }

    fn name(&self) -> &'static str {
        "Harman AIR SDK with custom key"
    }

    fn identifier(&self) -> &'static str {
        "harmanair_key"
    }

    fn uses_key(&self) -> bool {
        true
    }
}
