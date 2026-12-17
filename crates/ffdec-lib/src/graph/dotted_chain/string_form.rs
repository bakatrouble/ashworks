// SPDX-License-Identifier: LGPL-3.0-or-later
//! Raw-string form of `DottedChain` (split of `DottedChain.java` at
//! the string-conversion seam): Java `toString(...)` with
//! `raw = true`, i.e. `toRawString()`, plus `toList()`.
//!
//! The deobfuscated forms (`toPrintableString`, `toFilePath`,
//! `parsePrintable`) need `IdentifiersDeobfuscation`/`SWF` and land
//! with that slice (see file map, PARTIAL).

use super::DottedChain;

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

impl std::fmt::Display for DottedChain {
    /// Java `toString()` = `toRawString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_raw_string())
    }
}
