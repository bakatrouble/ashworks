// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (adapter core) of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2ConstantPool`.
//!
//! Mapping (recorded per reuse rule): FFDec's
//! `abc.constants` (`ConstantPool` of FFDec ABC types) maps
//! to the in-tree `ash_abc_core::structured::Abc` + its
//! `ash_abc_core::constant_pool::ConstantPool`. This adapter exposes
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

use crate::flash::abc::types::decimal128::Decimal128;
use crate::flash::helpers::utf8_helper::utf8_decode;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

/// AVM2 constant pool adapter (Java `AVM2ConstantPool` core).
#[derive(Debug, Clone)]
pub struct Avm2ConstantPool {
    abc: Rc<Abc>,
    /// String replacements by pool index (Java
    /// `setString` mutation overlay; the wrapped
    /// in-tree ABC is immutable, so renames live
    /// here and read back through `get_string`).
    /// Shared across clones (Java pool identity).
    string_overrides: Rc<std::cell::RefCell<std::collections::HashMap<i32, String>>>,
    /// Appended strings (Java `addString`); their
    /// indices follow the base pool strings.
    added_strings: Rc<std::cell::RefCell<Vec<String>>>,
}

impl Avm2ConstantPool {
    /// Wraps an in-tree ABC (Java constructor from `ABC`).
    #[must_use]
    pub fn new(abc: Rc<Abc>) -> Self {
        Self {
            abc,
            string_overrides: Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
            added_strings: Rc::new(std::cell::RefCell::new(Vec::new())),
        }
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

    /// Number of ints in the pool (Java
    /// `getIntCount`).
    #[must_use]
    pub fn get_int_count(&self) -> i32 {
        i32::try_from(self.abc.pool.ints.len()).unwrap_or(i32::MAX)
    }

    /// Number of uints in the pool (Java
    /// `getUIntCount`).
    #[must_use]
    pub fn get_uint_count(&self) -> i32 {
        i32::try_from(self.abc.pool.uints.len()).unwrap_or(i32::MAX)
    }

    /// Number of doubles in the pool (Java
    /// `getDoubleCount`).
    #[must_use]
    pub fn get_double_count(&self) -> i32 {
        i32::try_from(self.abc.pool.doubles.len()).unwrap_or(i32::MAX)
    }

    /// Number of decimals in the pool (Java
    /// `getDecimalCount`; 0 when the pool has none).
    #[must_use]
    pub fn get_decimal_count(&self) -> i32 {
        self.abc.pool.decimals.as_ref().map_or(0, |decimals| {
            i32::try_from(decimals.len()).unwrap_or(i32::MAX)
        })
    }

    /// Number of strings in the pool (Java
    /// `getStringCount`), including appended
    /// strings from `add_string`.
    #[must_use]
    pub fn get_string_count(&self) -> i32 {
        i32::try_from(self.abc.pool.strings.len() + self.added_strings.borrow().len())
            .unwrap_or(i32::MAX)
    }

    /// Number of namespaces in the pool (Java
    /// `getNamespaceCount`).
    #[must_use]
    pub fn get_namespace_count(&self) -> i32 {
        i32::try_from(self.abc.pool.namespaces.len()).unwrap_or(i32::MAX)
    }

    /// Number of floats in the pool (Java
    /// `getFloatCount`; the in-tree pool has no float
    /// section, so this is 0 until that lands).
    #[must_use]
    pub fn get_float_count(&self) -> i32 {
        0
    }

    /// Number of float4s in the pool (Java
    /// `getFloat4Count`; the in-tree pool has no float4
    /// section, so this is 0 until that lands).
    #[must_use]
    pub fn get_float4_count(&self) -> i32 {
        0
    }

    /// Float at a pool index (Java `getFloat`); the
    /// in-tree pool has no float section, so this is
    /// the documented 0.0 stand-in until that lands.
    #[must_use]
    pub fn get_float(&self, _index: i32) -> f32 {
        0.0
    }

    /// Float4 at a pool index (Java `getFloat4`); the
    /// in-tree pool has no float4 section (see
    /// `get_float`).
    #[must_use]
    pub fn get_float4(&self, _index: i32) -> [f32; 4] {
        [0.0; 4]
    }

    /// Decimal128 at a pool index (Java `getDecimal`);
    /// decoded from the in-tree pool's raw decimal128
    /// section. Index 0 / out-of-range
    /// yields the zero value (Java throws; port stand-in
    /// consistent with `get_int`).
    #[must_use]
    pub fn get_decimal128(&self, index: i32) -> Decimal128 {
        use crate::flash::abc::types::decimal128::Decimal128;
        if index <= 0 {
            return Decimal128::zero();
        }
        self.abc
            .pool
            .decimals
            .as_ref()
            .and_then(|decimals| decimals.get(usize::try_from(index).unwrap_or(0)))
            .map_or_else(Decimal128::zero, Decimal128::from_ieee_bytes)
    }

    /// Decimal at a pool index, rendered with Java
    /// `Decimal128.toString()` (the ASM-side rendering;
    /// AS contexts use `get_decimal128(..).to_action_script_string()`).
    #[must_use]
    pub fn get_decimal(&self, index: i32) -> String {
        self.get_decimal128(index).to_string()
    }

    /// Int at a pool index (Java `getInt`); 0 for
    /// index 0 / out-of-range (Java throws).
    #[must_use]
    pub fn get_int(&self, index: i32) -> i32 {
        if index <= 0 {
            return 0;
        }
        self.abc
            .pool
            .ints
            .get(usize::try_from(index).unwrap_or(0))
            .copied()
            .unwrap_or(0)
    }

    /// UInt at a pool index (Java `getUInt`); 0 for
    /// index 0 / out-of-range.
    #[must_use]
    pub fn get_uint(&self, index: i32) -> u32 {
        if index <= 0 {
            return 0;
        }
        self.abc
            .pool
            .uints
            .get(usize::try_from(index).unwrap_or(0))
            .copied()
            .unwrap_or(0)
    }

    /// Double at a pool index (Java `getDouble`); 0.0
    /// for index 0 / out-of-range.
    #[must_use]
    pub fn get_double(&self, index: i32) -> f64 {
        if index <= 0 {
            return 0.0;
        }
        let bits = self
            .abc
            .pool
            .doubles
            .get(usize::try_from(index).unwrap_or(0))
            .copied()
            .unwrap_or(0);
        f64::from_bits(bits)
    }

    /// String at a pool index (Java `getString`); empty for
    /// index 0 / out-of-range / invalid UTF-8. Reads
    /// through the mutation overlay (`set_string` /
    /// `add_string`).
    #[must_use]
    pub fn get_string(&self, index: i32) -> String {
        if index <= 0 {
            return String::new();
        }
        if let Some(replacement) = self.string_overrides.borrow().get(&index) {
            return replacement.clone();
        }
        let base_len = self.abc.pool.strings.len();
        let position = usize::try_from(index).unwrap_or(usize::MAX);
        if position >= base_len {
            return self
                .added_strings
                .borrow()
                .get(position - base_len)
                .cloned()
                .unwrap_or_default();
        }
        let Some(entry) = self.abc.pool.strings.get(position) else {
            return String::new();
        };
        utf8_decode(entry)
    }

    /// Appends a string and returns its index (Java
    /// `addString`, AVM2ConstantPool.java:430;
    /// never deduplicates).
    #[must_use]
    pub fn add_string(&self, value: &str) -> i32 {
        let mut added = self.added_strings.borrow_mut();
        added.push(value.to_string());
        i32::try_from(self.abc.pool.strings.len() + added.len() - 1).unwrap_or(i32::MAX)
    }

    /// Replaces the string at an index (Java
    /// `setString`, :551); recorded in the overlay
    /// (out-of-range indexes are kept rather than
    /// throwing, as elsewhere in this adapter).
    pub fn set_string(&self, index: i32, value: &str) {
        self.string_overrides
            .borrow_mut()
            .insert(index, value.to_string());
    }

    /// Index of the first string equal to `value`
    /// (Java `getStringId`, :987): `0` for the empty
    /// dummy slot, `-1` when absent and `add` is
    /// false.
    #[must_use]
    pub fn get_string_id(&self, value: &str, add: bool) -> i32 {
        let count = self.get_string_count();
        for index in 0..count {
            let candidate = if index == 0 {
                String::new()
            } else {
                self.get_string(index)
            };
            if candidate == value {
                return index;
            }
        }
        if add { self.add_string(value) } else { -1 }
    }

    /// Whether the multiname displays its
    /// namespace (Java `Multiname.doesDisplayNamespace`).
    /// Java defaults the flag to false (set only
    /// by deobfuscation passes, not ported), so
    /// this is always false here.
    #[must_use]
    pub fn multiname_does_display_namespace(&self, _index: i32) -> bool {
        false
    }

    /// Whether the multiname needs a name popped from
    /// the stack (Java `Multiname.needsName`).
    #[must_use]
    pub fn multiname_needs_name(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(
                Multiname::RTQNameL
                    | Multiname::RTQNameLA
                    | Multiname::MultinameL { .. }
                    | Multiname::MultinameLA { .. }
            )
        )
    }

    /// Whether the multiname needs a namespace popped
    /// from the stack (Java `Multiname.needsNs`).
    #[must_use]
    pub fn multiname_needs_ns(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(
                Multiname::RTQName { .. }
                    | Multiname::RTQNameA { .. }
                    | Multiname::RTQNameL
                    | Multiname::RTQNameLA
            )
        )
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
