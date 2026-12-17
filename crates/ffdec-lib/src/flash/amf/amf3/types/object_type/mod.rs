// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.ObjectType`
//! (model half; the `Map` interface half lives in `map_impl`).

pub mod map_impl;

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;
use crate::flash::amf::amf3::traits::Traits;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;

/// AMF3 object type (Java `ObjectType`).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectType {
    sealed_members: ListMap<String, Amf3Value>,
    dynamic_members: ListMap<String, Amf3Value>,
    serialized_members: ListMap<String, Amf3Value>,
    // null = not serialized or unknown (Java field comment)
    serialized_data: Option<Vec<u8>>,
    serialized: bool,
    traits: Traits,
}

impl ObjectType {
    /// Serialized-object constructor (Java
    /// `ObjectType(Traits, byte[], Map)`).
    #[must_use]
    pub fn new_serialized(
        traits: Traits,
        serialized_data: Option<Vec<u8>>,
        serialized_members: ListMap<String, Amf3Value>,
    ) -> Self {
        Self {
            traits,
            serialized_data,
            serialized_members,
            dynamic_members: ListMap::new(),
            sealed_members: ListMap::new(),
            serialized: true,
        }
    }

    /// Empty-object constructor (Java `ObjectType(Traits)`,
    /// delegating to the sealed/dynamic constructor).
    #[must_use]
    pub fn new(traits: Traits) -> Self {
        Self {
            sealed_members: ListMap::new(),
            dynamic_members: ListMap::new(),
            serialized_members: ListMap::new(),
            serialized_data: None,
            serialized: false,
            traits,
        }
    }

    /// Sealed/dynamic constructor (Java
    /// `ObjectType(Traits, Map, Map)`).
    #[must_use]
    pub fn with_members(
        traits: Traits,
        sealed_members: ListMap<String, Amf3Value>,
        dynamic_members: ListMap<String, Amf3Value>,
    ) -> Self {
        Self {
            sealed_members,
            dynamic_members,
            serialized_members: ListMap::new(),
            serialized_data: None,
            serialized: false,
            traits,
        }
    }

    /// Whether serialized (externalized) (Java `isSerialized`).
    #[must_use]
    pub const fn is_serialized(&self) -> bool {
        self.serialized
    }

    /// Traits (Java `getTraits`).
    #[must_use]
    pub const fn get_traits(&self) -> &Traits {
        &self.traits
    }

    /// Whether dynamic (Java `isDynamic`).
    #[must_use]
    pub fn is_dynamic(&self) -> bool {
        self.traits.is_dynamic()
    }

    /// Class name (Java `getClassName`).
    #[must_use]
    pub fn get_class_name(&self) -> &str {
        self.traits.get_class_name()
    }

    /// Sets serialized data (Java `setSerializedData`).
    pub fn set_serialized_data(&mut self, serialized_data: Option<Vec<u8>>) {
        self.serialized_data = serialized_data;
    }

    /// Serialized data (Java `getSerializedData`).
    #[must_use]
    pub fn get_serialized_data(&self) -> Option<&[u8]> {
        self.serialized_data.as_deref()
    }

    /// Sets serialized members (Java `setSerializedMembers`).
    pub fn set_serialized_members(&mut self, serialized_members: ListMap<String, Amf3Value>) {
        self.serialized_members = serialized_members;
    }

    /// Serialized members (Java `getSerializedMembers`).
    #[must_use]
    pub fn get_serialized_members(&self) -> ListMap<String, Amf3Value> {
        self.serialized_members.clone()
    }

    /// Sets sealed members (Java `setSealedMembers`).
    pub fn set_sealed_members(&mut self, sealed_members: ListMap<String, Amf3Value>) {
        self.sealed_members = sealed_members;
    }

    /// Sets dynamic members (Java `setDynamicMembers`).
    pub fn set_dynamic_members(&mut self, dynamic_members: ListMap<String, Amf3Value>) {
        self.dynamic_members = dynamic_members;
    }

    /// Sealed member count (Java `sealedMembersSize`).
    #[must_use]
    pub fn sealed_members_size(&self) -> usize {
        self.sealed_members.size()
    }

    /// Dynamic member count (Java `dynamicMembersSize`).
    #[must_use]
    pub fn dynamic_members_size(&self) -> usize {
        self.dynamic_members.size()
    }

    /// Serialized member count (Java `serializedMembersSize`).
    #[must_use]
    pub fn serialized_members_size(&self) -> usize {
        self.serialized_members.size()
    }

    pub(super) fn sealed_ref(&self) -> &ListMap<String, Amf3Value> {
        &self.sealed_members
    }

    pub(super) fn sealed_mut(&mut self) -> &mut ListMap<String, Amf3Value> {
        &mut self.sealed_members
    }

    pub(super) fn dynamic_ref(&self) -> &ListMap<String, Amf3Value> {
        &self.dynamic_members
    }

    pub(super) fn dynamic_mut(&mut self) -> &mut ListMap<String, Amf3Value> {
        &mut self.dynamic_members
    }

    pub(super) fn serialized_ref(&self) -> &ListMap<String, Amf3Value> {
        &self.serialized_members
    }

    pub(super) fn serialized_mut(&mut self) -> &mut ListMap<String, Amf3Value> {
        &mut self.serialized_members
    }
}

impl WithSubValues for ObjectType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        let mut ret: Vec<Amf3Value> = Vec::new();
        for key in self.dynamic_members.key_set() {
            ret.push(Amf3Value::Str(key));
        }
        ret.extend(self.dynamic_members.values_cloned());
        for key in self.sealed_members.key_set() {
            ret.push(Amf3Value::Str(key));
        }
        ret.extend(self.sealed_members.values_cloned());
        for key in self.serialized_members.key_set() {
            ret.push(Amf3Value::Str(key));
        }
        ret.extend(self.serialized_members.values_cloned());
        ret
    }
}

impl Amf3ValueType for ObjectType {}

impl fmt::Display for ObjectType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::Object(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
