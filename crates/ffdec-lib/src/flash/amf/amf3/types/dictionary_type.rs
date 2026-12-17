// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.DictionaryType`.
//!
//! Deviation: Java extends `ListMap` over an
//! `IdentityHashMap` (identity key semantics). The port keeps
//! an insertion-ordered entry list and matches keys by
//! instance identity for heap values, falling back to
//! structural equality for primitives (whose Java boxed
//! identity cannot survive Rust value cloning). Entries stay
//! in insertion order either way.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;

/// AMF3 dictionary type (Java `DictionaryType`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DictionaryType {
    weak_keys: bool,
    entries: Vec<(Amf3Value, Amf3Value)>,
}

impl DictionaryType {
    /// Constructs empty (Java `DictionaryType(boolean)`).
    #[must_use]
    pub const fn new(weak_keys: bool) -> Self {
        Self {
            weak_keys,
            entries: Vec::new(),
        }
    }

    /// Whether keys are weak (Java `hasWeakKeys`).
    #[must_use]
    pub const fn has_weak_keys(&self) -> bool {
        self.weak_keys
    }

    /// Number of entries (Java `size`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Whether empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Keys in insertion order (Java `keySet`).
    #[must_use]
    pub fn key_set(&self) -> Vec<Amf3Value> {
        self.entries.iter().map(|(key, _)| key.clone()).collect()
    }

    /// Values in insertion order (Java `values`).
    #[must_use]
    pub fn values(&self) -> Vec<Amf3Value> {
        self.entries
            .iter()
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// Entries in insertion order.
    #[must_use]
    pub fn entries(&self) -> &[(Amf3Value, Amf3Value)] {
        &self.entries
    }

    /// Value for `key` (Java `get`): instance identity for
    /// heap keys, equality for primitives (see module doc).
    #[must_use]
    pub fn get(&self, key: &Amf3Value) -> Option<&Amf3Value> {
        self.entries
            .iter()
            .find(|(entry_key, _)| entry_key.same_instance(key) || entry_key == key)
            .map(|(_, value)| value)
    }

    /// Whether the key is present (Java `containsKey`).
    #[must_use]
    pub fn contains_key(&self, key: &Amf3Value) -> bool {
        self.get(key).is_some()
    }

    /// Inserts or replaces the entry for an identical key
    /// (Java `put` over the identity map); returns the
    /// previous value.
    pub fn put(&mut self, key: Amf3Value, value: Amf3Value) -> Option<Amf3Value> {
        if let Some((_, existing)) = self
            .entries
            .iter_mut()
            .find(|(entry_key, _)| entry_key.same_instance(&key) || entry_key == &key)
        {
            return Some(std::mem::replace(existing, value));
        }
        self.entries.push((key, value));
        None
    }
}

impl WithSubValues for DictionaryType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        let mut ret = self.key_set();
        ret.extend(self.values());
        ret
    }
}

impl Amf3ValueType for DictionaryType {}

impl fmt::Display for DictionaryType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::Dictionary(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
