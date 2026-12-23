// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Map<String, Object>` half of the port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.ObjectType`
//! (Java `ObjectType.java:209-496`).

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;

use super::ObjectType;

impl ObjectType {
    /// Total key count (Java `size` over `keySet`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.key_set().len()
    }

    /// Whether all three member maps are empty (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dynamic_ref().is_empty()
            && self.sealed_ref().is_empty()
            && self.serialized_ref().is_empty()
    }

    /// Whether the key exists in any member map (Java
    /// `containsKey`).
    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.contains_dynamic_member(key)
            || self.contains_sealed_member(key)
            || self.contains_serialized_member(key)
    }

    /// Whether a sealed member exists (Java
    /// `containsSealedMember`).
    #[must_use]
    pub fn contains_sealed_member(&self, name: &str) -> bool {
        self.sealed_ref().contains_key(&name.to_string())
    }

    /// Whether a dynamic member exists (Java
    /// `containsDynamicMember`).
    #[must_use]
    pub fn contains_dynamic_member(&self, name: &str) -> bool {
        self.dynamic_ref().contains_key(&name.to_string())
    }

    /// Whether a serialized member exists (Java
    /// `containsSerializedMember`).
    #[must_use]
    pub fn contains_serialized_member(&self, name: &str) -> bool {
        self.serialized_ref().contains_key(&name.to_string())
    }

    /// Whether any member map holds the value (Java
    /// `containsValue`).
    #[must_use]
    pub fn contains_value(&self, value: &Amf3Value) -> bool {
        self.dynamic_ref().contains_value(value)
            || self.sealed_ref().contains_value(value)
            || self.serialized_ref().contains_value(value)
    }

    /// Member lookup, dynamic then sealed then serialized
    /// (Java `get`).
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Amf3Value> {
        let key = key.to_string();
        if self.dynamic_ref().contains_key(&key) {
            return self.dynamic_ref().get(&key);
        }
        if self.sealed_ref().contains_key(&key) {
            return self.sealed_ref().get(&key);
        }
        self.serialized_ref().get(&key)
    }

    /// Sealed member (Java `getSealedMember`).
    #[must_use]
    pub fn get_sealed_member(&self, key: &str) -> Option<&Amf3Value> {
        self.sealed_ref().get(&key.to_string())
    }

    /// Dynamic member (Java `getDynamicMember`).
    #[must_use]
    pub fn get_dynamic_member(&self, key: &str) -> Option<&Amf3Value> {
        self.dynamic_ref().get(&key.to_string())
    }

    /// Serialized member (Java `getSerializedMember`).
    #[must_use]
    pub fn get_serialized_member(&self, key: &str) -> Option<&Amf3Value> {
        self.serialized_ref().get(&key.to_string())
    }

    /// Puts a dynamic member (Java `put` delegates here).
    pub fn put(&mut self, key: &str, value: Amf3Value) -> Option<Amf3Value> {
        self.put_dynamic_member(key, value)
    }

    /// Puts a dynamic member, removing any existing member
    /// with the same key (Java `putDynamicMember`).
    pub fn put_dynamic_member(&mut self, key: &str, value: Amf3Value) -> Option<Amf3Value> {
        self.remove(key);
        self.dynamic_mut().put(key.to_string(), value)
    }

    /// Puts a sealed member (Java `putSealedMember`).
    pub fn put_sealed_member(&mut self, key: &str, value: Amf3Value) -> Option<Amf3Value> {
        self.remove(key);
        self.sealed_mut().put(key.to_string(), value)
    }

    /// Puts a serialized member (Java `putSerializedMember`).
    pub fn put_serialized_member(&mut self, key: &str, value: Amf3Value) -> Option<Amf3Value> {
        self.remove(key);
        self.serialized_mut().put(key.to_string(), value)
    }

    /// Removes the member from whichever map holds it,
    /// dynamic first (Java `remove`).
    pub fn remove(&mut self, key: &str) -> Option<Amf3Value> {
        let key = key.to_string();
        if self.dynamic_ref().contains_key(&key) {
            return self.dynamic_mut().remove(&key);
        }
        if self.sealed_ref().contains_key(&key) {
            return self.sealed_mut().remove(&key);
        }
        if self.serialized_ref().contains_key(&key) {
            return self.serialized_mut().remove(&key);
        }
        None
    }

    /// Puts all as dynamic members (Java `putAll`).
    pub fn put_all(&mut self, members: &ListMap<String, Amf3Value>) {
        for (key, value) in members.entry_set() {
            self.put(&key, value.clone());
        }
    }

    /// Puts all dynamic members (Java `putAllDynamicMember`).
    pub fn put_all_dynamic_member(&mut self, members: &ListMap<String, Amf3Value>) {
        for (key, value) in members.entry_set() {
            self.put_dynamic_member(&key, value.clone());
        }
    }

    /// Puts all sealed members (Java `putAllSealedMember`).
    pub fn put_all_sealed_member(&mut self, members: &ListMap<String, Amf3Value>) {
        for (key, value) in members.entry_set() {
            self.put_sealed_member(&key, value.clone());
        }
    }

    /// Puts all serialized members (Java `putAllSerializedMember`).
    pub fn put_all_serialized_member(&mut self, members: &ListMap<String, Amf3Value>) {
        for (key, value) in members.entry_set() {
            self.put_serialized_member(&key, value.clone());
        }
    }

    /// Clears all member maps (Java `clear`).
    pub fn clear(&mut self) {
        self.clear_dynamic_members();
        self.clear_sealed_members();
        self.clear_serialized_members();
    }

    /// Clears dynamic members (Java `clearDynamicMembers`).
    pub fn clear_dynamic_members(&mut self) {
        self.dynamic_mut().clear();
    }

    /// Clears sealed members (Java `clearSealedMembers`).
    pub fn clear_sealed_members(&mut self) {
        self.sealed_mut().clear();
    }

    /// Clears serialized members (Java `clearSerializedMembers`).
    pub fn clear_serialized_members(&mut self) {
        self.serialized_mut().clear();
    }

    /// Union of keys: sealed, then dynamic, then serialized,
    /// de-duplicated (Java `keySet`).
    #[must_use]
    pub fn key_set(&self) -> Vec<String> {
        let mut ret: Vec<String> = Vec::new();
        for key in self
            .sealed_ref()
            .key_set()
            .into_iter()
            .chain(self.dynamic_ref().key_set())
            .chain(self.serialized_ref().key_set())
        {
            if !ret.contains(&key) {
                ret.push(key);
            }
        }
        ret
    }

    /// Sealed keys (Java `sealedMembersKeySet`).
    #[must_use]
    pub fn sealed_members_key_set(&self) -> Vec<String> {
        self.sealed_ref().key_set()
    }

    /// Dynamic keys (Java `dynamicMembersKeySet`).
    #[must_use]
    pub fn dynamic_members_key_set(&self) -> Vec<String> {
        self.dynamic_ref().key_set()
    }

    /// Serialized keys (Java `serializedMembersKeySet`).
    #[must_use]
    pub fn serialized_members_key_set(&self) -> Vec<String> {
        self.serialized_ref().key_set()
    }

    /// Values in `keySet` order (Java `values`: dynamic wins,
    /// then sealed, then serialized).
    #[must_use]
    pub fn values(&self) -> Vec<Amf3Value> {
        let mut ret: Vec<Amf3Value> = Vec::new();
        for key in self.key_set() {
            if self.dynamic_ref().contains_key(&key) {
                if let Some(value) = self.dynamic_ref().get(&key) {
                    ret.push(value.clone());
                }
            } else if self.sealed_ref().contains_key(&key) {
                if let Some(value) = self.sealed_ref().get(&key) {
                    ret.push(value.clone());
                }
            } else if let Some(value) = self.serialized_ref().get(&key) {
                ret.push(value.clone());
            }
        }
        ret
    }

    /// Entries in `keySet` order (Java `entrySet`).
    #[must_use]
    pub fn entry_set(&self) -> Vec<(String, Amf3Value)> {
        self.key_set()
            .into_iter()
            .filter_map(|key| self.get(&key).cloned().map(|value| (key, value)))
            .collect()
    }
}
