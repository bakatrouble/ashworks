// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `MethodId.java`
//! (`flash/search/MethodId.java:24-49`).
//!
//! Documented deviation: Java `MethodId` has no
//! `equals`/`hashCode` override (identity
//! equality); the port derives value equality,
//! consistent with the other record ports.

/// Method identifier (Java `MethodId`): the trait
/// id (global trait index or a `TRAIT_*`
/// initializer constant), the owning class index
/// (-1 outside classes), and the method index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodId {
    trait_id: i32,
    class_index: i32,
    method_index: i32,
}

impl MethodId {
    /// New method id (Java constructor).
    #[must_use]
    pub const fn new(trait_id: i32, class_index: i32, method_index: i32) -> Self {
        Self {
            trait_id,
            class_index,
            method_index,
        }
    }

    /// Trait id (Java `getTraitId`).
    #[must_use]
    pub const fn trait_id(&self) -> i32 {
        self.trait_id
    }

    /// Class index (Java `getClassIndex`).
    #[must_use]
    pub const fn class_index(&self) -> i32 {
        self.class_index
    }

    /// Method index (Java `getMethodIndex`).
    #[must_use]
    pub const fn method_index(&self) -> i32 {
        self.method_index
    }
}
