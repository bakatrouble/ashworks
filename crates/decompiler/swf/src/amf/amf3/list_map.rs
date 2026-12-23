// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.ListMap`
//! (insertion-ordered map, Java `LinkedHashMap` analogue).
//!
//! Deviation: the Java `useIdentityMap` constructor
//! (`IdentityHashMap` backing) has no generic Rust equivalent;
//! its sole user, `DictionaryType`, carries its own
//! identity-keyed entry list instead. This port implements
//! the equality-backed map (Java default constructor).

use std::collections::HashMap;
use std::hash::Hash;

/// Insertion-ordered map (Java `ListMap`).
#[derive(Debug, Clone, Default)]
pub struct ListMap<K, V> {
    ordered_keys: Vec<K>,
    map: HashMap<K, V>,
}

impl<K: Clone + Eq + Hash, V> ListMap<K, V> {
    /// Constructs an empty map (Java `ListMap()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            ordered_keys: Vec::new(),
            map: HashMap::new(),
        }
    }

    /// Number of entries (Java `size`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.map.len()
    }

    /// Whether empty (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Whether the key is present (Java `containsKey`).
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// Whether any value equals `value` (Java `containsValue`).
    #[must_use]
    pub fn contains_value(&self, value: &V) -> bool
    where
        V: PartialEq,
    {
        self.map.values().any(|v| v == value)
    }

    /// Value for `key`, if any (Java `get`).
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    /// Inserts or replaces (Java `put`); returns the previous
    /// value. Re-putting a key keeps its original position
    /// (`LinkedHashSet` semantics, `ListMap.java:106-109`).
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        if !self.ordered_keys.contains(&key) {
            self.ordered_keys.push(key.clone());
        }
        self.map.insert(key, value)
    }

    /// Removes a key (Java `remove`); returns the previous value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(pos) = self.ordered_keys.iter().position(|k| k == key) {
            self.ordered_keys.remove(pos);
        }
        self.map.remove(key)
    }

    /// Inserts all entries (Java `putAll`).
    pub fn put_all(&mut self, other: &ListMap<K, V>)
    where
        V: Clone,
    {
        for key in &other.ordered_keys {
            if let Some(value) = other.map.get(key) {
                self.put(key.clone(), value.clone());
            }
        }
    }

    /// Inserts all entries from pairs (Java constructor
    /// `ListMap(Map)` bulk load).
    pub fn extend_from(&mut self, entries: impl IntoIterator<Item = (K, V)>) {
        for (key, value) in entries {
            self.put(key, value);
        }
    }

    /// Removes all entries (Java `clear`).
    pub fn clear(&mut self) {
        self.ordered_keys.clear();
        self.map.clear();
    }

    /// Keys in insertion order (Java `keySet`).
    #[must_use]
    pub fn key_set(&self) -> Vec<K> {
        self.ordered_keys.clone()
    }

    /// Values in key insertion order (Java `values`).
    #[must_use]
    pub fn values(&self) -> Vec<&V> {
        self.ordered_keys
            .iter()
            .filter_map(|key| self.map.get(key))
            .collect()
    }

    /// Owned values in key insertion order.
    #[must_use]
    pub fn values_cloned(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.ordered_keys
            .iter()
            .filter_map(|key| self.map.get(key).cloned())
            .collect()
    }

    /// Entries in key insertion order (Java `entrySet`).
    #[must_use]
    pub fn entry_set(&self) -> Vec<(K, &V)> {
        self.ordered_keys
            .iter()
            .filter_map(|key| self.map.get(key).map(|value| (key.clone(), value)))
            .collect()
    }
}

impl<K: Clone + Eq + Hash, V: PartialEq> PartialEq for ListMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        if self.size() != other.size() {
            return false;
        }
        self.ordered_keys
            .iter()
            .all(|key| self.map.get(key) == other.map.get(key))
    }
}

impl<K: Clone + Eq + Hash, V> FromIterator<(K, V)> for ListMap<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = Self::new();
        map.extend_from(iter);
        map
    }
}
