// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ClassPath.java`
//! (flash/abc/ClassPath.java:21-119).
//!
//! Documented deviations: the Java SWF back-reference
//! is dropped (only `toPrintableString` used it, and
//! that SWF-bound form degrades to the raw form
//! here, as elsewhere in the port).

use crate::graph::dotted_chain::DottedChain;
use std::collections::hash_map::DefaultHasher;

/// Class path (Java `ClassPath`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassPath {
    /// Package chain (Java `packageStr`; top-level
    /// when null upstream).
    pub package_str: DottedChain,
    /// Class name (Java `className`).
    pub class_name: String,
    /// Namespace suffix (Java `namespaceSuffix`).
    pub namespace_suffix: Option<String>,
}

impl ClassPath {
    /// Constructs from parts (Java constructor;
    /// null package = top-level, SWF dropped).
    #[must_use]
    pub fn new(
        package_str: Option<DottedChain>,
        class_name: String,
        namespace_suffix: Option<String>,
    ) -> Self {
        Self {
            package_str: package_str.unwrap_or_else(DottedChain::top_level),
            class_name,
            namespace_suffix,
        }
    }

    /// Raw string (Java `toRawString`).
    #[must_use]
    pub fn to_raw_string(&self) -> String {
        self.package_str
            .add(
                false,
                &self.class_name,
                self.namespace_suffix.as_deref().unwrap_or(""),
            )
            .to_raw_string()
    }

    /// Java `hashCode` (ClassPath.java:83-89 field
    /// formula; component hashes are Rust `Hash`
    /// values — documented approximation).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        use std::hash::{Hash, Hasher};

        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java int hashCode wraps the 64-bit hash to 32 bits"
        )]
        fn field_hash<T: Hash>(value: &T) -> i32 {
            let mut hasher = DefaultHasher::new();
            value.hash(&mut hasher);
            hasher.finish() as i32
        }
        let mut hash = 3_i32;
        hash = 31_i32
            .wrapping_mul(hash)
            .wrapping_add(field_hash(&self.package_str));
        hash = 31_i32
            .wrapping_mul(hash)
            .wrapping_add(field_hash(&self.class_name));
        hash = 31_i32
            .wrapping_mul(hash)
            .wrapping_add(field_hash(&self.namespace_suffix));
        hash
    }
}

impl std::fmt::Display for ClassPath {
    /// Java `toString` (printable form; raw stand-in,
    /// module doc).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_raw_string())
    }
}
