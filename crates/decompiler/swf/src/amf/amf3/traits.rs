// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.Traits`.
//!
//! Deviation: Java stores sealed member names in a
//! `LinkedHashSet`; the port keeps an insertion-ordered,
//! duplicate-free `Vec` with set equality/hash semantics
//! (Java `Traits.equals`/`hashCode`, `Traits.java:84-122`).

use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// AMF3 traits (Java `Traits`).
#[derive(Debug, Clone)]
pub struct Traits {
    class_name: String,
    dynamic: bool,
    sealed_member_names: Vec<String>,
}

impl Traits {
    /// Constructs traits (Java `Traits(String, boolean, Collection)`).
    #[must_use]
    pub fn new(
        class_name: &str,
        dynamic: bool,
        sealed_member_names: impl IntoIterator<Item = String>,
    ) -> Self {
        let mut names: Vec<String> = Vec::new();
        for name in sealed_member_names {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Self {
            class_name: class_name.to_string(),
            dynamic,
            sealed_member_names: names,
        }
    }

    /// Class name (Java `getClassName`).
    #[must_use]
    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }

    /// Whether dynamic (Java `isDynamic`).
    #[must_use]
    pub const fn is_dynamic(&self) -> bool {
        self.dynamic
    }

    /// Sealed member names, insertion ordered (Java
    /// `getSealedMemberNames`).
    #[must_use]
    pub fn get_sealed_member_names(&self) -> Vec<String> {
        self.sealed_member_names.clone()
    }

    /// Sets class name (Java `setClassName`).
    pub fn set_class_name(&mut self, class_name: &str) {
        self.class_name = class_name.to_string();
    }

    /// Sets dynamic flag (Java `setDynamic`).
    pub const fn set_dynamic(&mut self, dynamic: bool) {
        self.dynamic = dynamic;
    }

    /// Sets sealed member names (Java `setSealedMemberNames`).
    pub fn set_sealed_member_names(
        &mut self,
        sealed_member_names: impl IntoIterator<Item = String>,
    ) {
        let mut names: Vec<String> = Vec::new();
        for name in sealed_member_names {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        self.sealed_member_names = names;
    }
}

impl PartialEq for Traits {
    fn eq(&self, other: &Self) -> bool {
        if self.dynamic != other.dynamic {
            return false;
        }
        if self.class_name != other.class_name {
            return false;
        }
        let mine: HashSet<&str> = self
            .sealed_member_names
            .iter()
            .map(String::as_str)
            .collect();
        let theirs: HashSet<&str> = other
            .sealed_member_names
            .iter()
            .map(String::as_str)
            .collect();
        mine == theirs
    }
}

impl Eq for Traits {}

impl Hash for Traits {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.class_name.hash(state);
        self.dynamic.hash(state);
        // Order-independent combination, mirroring Java
        // `Set.hashCode` (sum of element hashes).
        let mut combined: u64 = 0;
        for name in &self.sealed_member_names {
            let mut element_hasher = DefaultHasher::new();
            name.hash(&mut element_hasher);
            combined = combined.wrapping_add(element_hasher.finish());
        }
        combined.hash(state);
    }
}
