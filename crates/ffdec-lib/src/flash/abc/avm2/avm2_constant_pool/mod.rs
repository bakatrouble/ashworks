// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (adapter core) of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2ConstantPool`.
//!
//! Mapping (recorded per reuse rule): FFDec's
//! `abc.constants` (`ConstantPool` of FFDec ABC types) maps
//! to the in-tree `abc::structured::Abc` + its
//! `abc::constant_pool::ConstantPool`. This adapter exposes
//! the Java-mirrored accessors the AVM2 pipeline uses
//! (`getString`, `getMultinameCount`, multiname
//! name/namespace indices, attribute test); name
//! resolution (`Multiname.getName*`, `Namespace`,
//! `NamespaceSet`, `ABC.findCustomNsOfMultiname`) ports in
//! the `name_resolution` submodule onto the same in-tree
//! types; the remaining Java methods (trait search,
//! printing) port with the AVM2Code/model slices.
//! Out-of-range or non-UTF-8 pool access yields
//! empty/zero instead of Java's
//! `IndexOutOfBoundsException` (documented).
//! String indices are 1-based like ABC (index 0 = empty).

mod find_custom_ns;
mod multiname_name;
mod name_resolution;

pub use name_resolution::{
    KIND_EXPLICIT, KIND_NAMESPACE, KIND_PACKAGE, KIND_PACKAGE_INTERNAL, KIND_PRIVATE,
    KIND_PROTECTED, KIND_STATIC_PROTECTED, namespace_kind_to_prefix,
};

use std::rc::Rc;

use abc::constant_pool::Multiname;
use abc::structured::Abc;

/// AVM2 constant pool adapter (Java `AVM2ConstantPool` core).
#[derive(Debug)]
pub struct Avm2ConstantPool {
    abc: Rc<Abc>,
}

impl Avm2ConstantPool {
    /// Wraps an in-tree ABC (Java constructor from `ABC`).
    #[must_use]
    pub fn new(abc: Rc<Abc>) -> Self {
        Self { abc }
    }

    /// The wrapped ABC.
    #[must_use]
    pub fn abc(&self) -> &Rc<Abc> {
        &self.abc
    }

    /// Multiname count including the dummy slot 0 (Java
    /// `getMultinameCount` = `constant_multiname.size()`).
    #[must_use]
    pub fn get_multiname_count(&self) -> i32 {
        i32::try_from(self.abc.pool.multinames.len()).unwrap_or(i32::MAX)
    }

    /// String at a pool index (Java `getString`); empty for
    /// index 0 / out-of-range / invalid UTF-8.
    #[must_use]
    pub fn get_string(&self, index: i32) -> String {
        if index <= 0 {
            return String::new();
        }
        let Some(entry) = self
            .abc
            .pool
            .strings
            .get(usize::try_from(index).unwrap_or(usize::MAX))
        else {
            return String::new();
        };
        String::from_utf8_lossy(entry).into_owned()
    }

    /// Multiname at an index (Java `getMultiname`).
    #[must_use]
    pub fn get_multiname(&self, index: i32) -> Option<&Multiname> {
        if index <= 0 {
            return None;
        }
        self.abc
            .pool
            .multinames
            .get(usize::try_from(index).unwrap_or(usize::MAX))
    }

    /// Multiname name index (Java `multiname.name_index`).
    #[must_use]
    pub fn multiname_name_index(&self, index: i32) -> i32 {
        match self.get_multiname(index) {
            Some(
                Multiname::QName { name, .. }
                | Multiname::QNameA { name, .. }
                | Multiname::RTQName { name, .. }
                | Multiname::RTQNameA { name, .. }
                | Multiname::Multiname { name, .. }
                | Multiname::MultinameA { name, .. }
                | Multiname::TypeName { name, .. },
            ) => i32::try_from(*name).unwrap_or(i32::MAX),
            _ => 0,
        }
    }

    /// Multiname namespace index (Java
    /// `multiname.namespace_index`; 0 when the kind has none).
    #[must_use]
    pub fn multiname_namespace_index(&self, index: i32) -> i32 {
        match self.get_multiname(index) {
            Some(Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. }) => {
                i32::try_from(*ns).unwrap_or(i32::MAX)
            }
            _ => 0,
        }
    }

    /// Whether the multiname is an attribute multiname
    /// (Java `multiname.isAttribute()`).
    #[must_use]
    pub fn multiname_is_attribute(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(
                Multiname::QNameA { .. }
                    | Multiname::RTQNameA { .. }
                    | Multiname::RTQNameLA
                    | Multiname::MultinameA { .. }
                    | Multiname::MultinameLA { .. }
            )
        )
    }

    /// Multiname name string (Java
    /// `getMultiname(index).name` resolved via `getString`).
    #[must_use]
    pub fn multiname_name(&self, index: i32) -> String {
        self.get_string(self.multiname_name_index(index))
    }
}
