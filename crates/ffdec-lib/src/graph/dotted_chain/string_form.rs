// SPDX-License-Identifier: LGPL-3.0-or-later
//! Raw-string form of `DottedChain` (split of `DottedChain.java` at
//! the string-conversion seam): Java `toString(...)` with
//! `raw = true`, i.e. `toRawString()`, plus `toList()`.
//!
//! The deobfuscated forms (`toPrintableString`, `toFilePath`,
//! `parsePrintable`) need `IdentifiersDeobfuscation`/`SWF` and land
//! with that slice (see file map, PARTIAL).

use super::DottedChain;

/// Java `String.hashCode()` over UTF-16 code units
/// (`h = 31 * h + unit`), wrapping, as used by
/// `Objects.hashCode(String)` in the ported hash codes.
pub(crate) fn java_string_hash(s: &str) -> i32 {
    let mut hash: i32 = 0;
    for unit in s.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    hash
}

impl DottedChain {
    /// Raw string with namespace suffixes (Java `toRawString()`):
    /// parts joined by `.`, attributes prefixed with `@`.
    #[must_use]
    pub fn to_raw_string(&self) -> String {
        self.raw_form(true)
    }

    /// Raw string without namespace suffixes (Java
    /// `toString(..., withSuffix = false)` raw form).
    #[must_use]
    pub fn to_raw_string_no_suffix(&self) -> String {
        self.raw_form(false)
    }

    fn raw_form(&self, with_suffix: bool) -> String {
        if self.parts().is_empty() {
            return String::new();
        }
        let mut ret = String::new();
        for (i, part) in self.parts().iter().enumerate() {
            if i > 0 {
                ret.push('.');
            }
            if part.attribute {
                ret.push('@');
            }
            // Java: raw form always prints the part name as-is
            // (the `*` special case only matters in printable form).
            ret.push_str(&part.name);
            if with_suffix {
                ret.push_str(&part.namespace_suffix);
            }
        }
        ret
    }

    /// Part names as a list (Java `toList()`).
    #[must_use]
    pub fn to_list(&self) -> Vec<String> {
        self.parts().iter().map(|part| part.name.clone()).collect()
    }
}

impl DottedChain {
    /// Java `hashCode()`: `7`, then `41 * hash + parts.hashCode()`
    /// where the list hash is `31`-based over `PathPart` hashes
    /// (`79`-based over name/attribute/suffix).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut list_hash: i32 = 1;
        for part in self.parts() {
            let mut part_hash: i32 = 5;
            part_hash = part_hash
                .wrapping_mul(79)
                .wrapping_add(java_string_hash(&part.name));
            part_hash = part_hash
                .wrapping_mul(79)
                .wrapping_add(i32::from(part.attribute));
            part_hash = part_hash
                .wrapping_mul(79)
                .wrapping_add(java_string_hash(&part.namespace_suffix));
            list_hash = list_hash.wrapping_mul(31).wrapping_add(part_hash);
        }
        41 * 7 + list_hash
    }
}

impl std::fmt::Display for DottedChain {
    /// Java `toString()` = `toRawString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_raw_string())
    }
}
