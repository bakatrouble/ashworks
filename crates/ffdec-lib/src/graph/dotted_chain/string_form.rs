// SPDX-License-Identifier: LGPL-3.0-or-later
//! String forms of `DottedChain` (split of
//! `DottedChain.java` at the string-conversion seam):
//! Java `toString(...)` raw (`toRawString()`) and printable
//! (`toPrintableString` / `toFilePath`, 6e-93) forms,
//! plus `toList()`.

use std::collections::HashSet;

use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::identifiers_deobfuscation::escape::unescape_o_identifier;
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::flash::swf::Swf;

use super::{DottedChain, DottedChainSegment};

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
    /// Parses a dotted chain from a deobfuscated
    /// (printable) string (Java static
    /// `parsePrintable`, DottedChain.java:167):
    /// `None` -> EMPTY, `""` -> TOPLEVEL, parts
    /// unescaped through the SWF replacement map.
    #[must_use]
    pub fn parse_printable(swf: &Swf, name: Option<&str>) -> Self {
        match name {
            None => Self::empty(),
            Some("") => Self::top_level(),
            Some(name) => Self {
                parts: name
                    .split('.')
                    .map(|part| {
                        DottedChainSegment::new(unescape_o_identifier(swf, part), false, "")
                    })
                    .collect(),
            },
        }
    }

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

    /// Full string form (Java protected `toString`,
    /// DottedChain.java:466): parts joined by `.`,
    /// `@` for attributes, printable identifiers
    /// unless `raw` (a trailing `*` always prints raw).
    #[must_use]
    pub fn to_string_with<S: std::hash::BuildHasher>(
        &self,
        used_deobfuscations: &mut HashSet<String, S>,
        swf: Option<&Swf>,
        as3: bool,
        raw: bool,
        with_suffix: bool,
    ) -> String {
        if self.parts().is_empty() {
            return String::new();
        }
        let mut ret = String::new();
        for (index, part) in self.parts().iter().enumerate() {
            if index > 0 {
                ret.push('.');
            }
            if part.attribute {
                ret.push('@');
            }
            let last_star = index + 1 == self.parts().len() && part.name == "*";
            if raw || last_star {
                ret.push_str(&part.name);
            } else {
                ret.push_str(&print_identifier(
                    swf,
                    used_deobfuscations,
                    as3,
                    &part.name,
                    &[],
                ));
            }
            if with_suffix {
                ret.push_str(&part.namespace_suffix);
            }
        }
        ret
    }

    /// Printable string (Java `toPrintableString`,
    /// DottedChain.java:534).
    #[must_use]
    pub fn to_printable_string<S: std::hash::BuildHasher>(
        &self,
        used_deobfuscations: &mut HashSet<String, S>,
        swf: Option<&Swf>,
        as3: bool,
    ) -> String {
        self.to_string_with(used_deobfuscations, swf, as3, false, true)
    }

    /// File path form (Java `toFilePath`,
    /// DottedChain.java:497): parts joined by the
    /// platform separator (`/` in this port) after
    /// `makeFileName` sanitization of each printed part.
    #[must_use]
    pub fn to_file_path(&self, swf: Option<&Swf>) -> String {
        if self.parts().is_empty() {
            return String::new();
        }
        let mut ret = String::new();
        for (index, part) in self.parts().iter().enumerate() {
            if index > 0 {
                ret.push('/');
            }
            let mut used: HashSet<String> = HashSet::new();
            let printed = print_identifier(swf, &mut used, true, &part.name, &[]);
            ret.push_str(&make_file_name(&printed));
        }
        ret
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
