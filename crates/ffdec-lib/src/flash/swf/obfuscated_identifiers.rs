// SPDX-License-Identifier: LGPL-3.0-or-later
//! Obfuscated-identifier replacement map accessors
//! (Java `SWF.getObfuscatedIdentifiersMap` — a live
//! insertion-ordered `LinkedHashMap<String,String>`
//! shared by the deobfuscation passes).
//!
//! The port stores ordered pairs behind an `RwLock`
//! (the map is mutated through shared `&Swf`
//! references during printing, as in Java; the lock
//! keeps `Swf: Sync` for the parallel conversion
//! pools, FLEX-261 slice A).

use super::Swf;

impl Swf {
    /// Replacement for an obfuscated identifier
    /// (Java `obfuscatedIdentifiersMap.get(name)`).
    #[must_use]
    pub fn obfuscated_identifier(&self, name: &str) -> Option<String> {
        self.obfuscated_identifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    /// Records a replacement, replacing any earlier
    /// value in place (Java `LinkedHashMap.put`).
    pub fn put_obfuscated_identifier(&self, name: String, replacement: String) {
        let mut entries = self
            .obfuscated_identifiers
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = entries.iter_mut().find(|(key, _)| *key == name) {
            existing.1 = replacement;
        } else {
            entries.push((name, replacement));
        }
    }

    /// Snapshot of the replacements in insertion
    /// order (Java entry-set iteration).
    #[must_use]
    pub fn obfuscated_identifiers(&self) -> Vec<(String, String)> {
        self.obfuscated_identifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Whether some obfuscated name maps to
    /// `value` (Java `map.containsValue(value)`).
    #[must_use]
    pub fn obfuscated_identifiers_contains_value(&self, value: &str) -> bool {
        self.obfuscated_identifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|(_, entry_value)| entry_value == value)
    }

    /// Number of recorded replacements (Java
    /// `map.size()`).
    #[must_use]
    pub fn obfuscated_identifiers_len(&self) -> usize {
        self.obfuscated_identifiers
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Whether the SWF has any AS3 string-pool
    /// entry equal to `value` (Java
    /// `as3StringConstantExists`).
    #[must_use]
    pub fn as3_string_constant_exists(&self, value: &str) -> bool {
        self.abc_list().iter().any(|abc| {
            abc.pool
                .strings
                .iter()
                .skip(1)
                .any(|entry| crate::flash::helpers::utf8_helper::utf8_decode(entry) == value)
        })
    }
}
