// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.IdentifiersDeobfuscation`
//! (split: `valid` validity/reserved checks,
//! `escape` paragraph escaping, `print` printable
//! identifiers + caches, `rename` instance/package
//! renaming).
//!
//! Documented deviations:
//! - `Configuration.autoDeobfuscateIdentifiers`
//!   shipped default is `false`
//!   (`@ConfigurationDefaultBoolean(false)`,
//!   Configuration.java:1181-1183) and
//!   `limitSameChars` is 20 (`:747`); the port's
//!   Configuration stand-ins are those constants
//!   (no Configuration port yet, crate-wide).
//! - The name caches are thread-local memo tables
//!   (Java `Cache` is a disk-backed memo with the
//!   same pure-function values).
//! - Unicode identifier validity approximates
//!   Java's `\p{Lu}`-category patterns with Rust
//!   alphabetic/alphanumeric classes (combining
//!   marks excluded; ASCII behavior identical).
//! - `getReplacementsFromDoc` is deferred: its
//!   only Java consumers are the AS2/AS3 text
//!   parsers (`ActionScript2Parser`,
//!   `ActionScript3Parser`), which belong to the
//!   pcode parser port (census row for
//!   `flash/action/parser/script`).

pub mod abc_rename;
/// Paragraph escaping (defined in `graph::identifiers`);
/// re-exported here for the existing path.
pub use crate::graph::identifiers::escape;
pub mod heuristic_names;
pub mod heuristic_traits;
pub mod pool_rename;
/// Printable identifiers (defined in
/// `graph::identifiers`); re-exported here.
pub use crate::graph::identifiers::print;
pub mod rename;
pub mod rename_driver;
pub mod rename_usages;
pub mod swf_rename;
/// Validity/reserved checks (defined in
/// `graph::identifiers`); re-exported here.
pub use crate::graph::identifiers::valid;

/// Identifier statics (defined in `graph::identifiers` with
/// the validity/print data); re-exported here for the
/// existing `identifiers_deobfuscation::` paths.
pub use crate::graph::identifiers::{
    DEFAULT_FOO_SIZE, FOO_CHARACTERS, FOO_JOIN_CHARACTERS, RESERVED_WORDS_AS2, RESERVED_WORDS_AS3,
    RESERVED_WORDS_AS3_2, SAFE_CLASS_PREFIX, SAFE_PACKAGE_PREFIX, SAFE_STRING_PREFIX,
    SYNTACTIC_KEYWORDS_AS3, VALID_FIRST_CHARACTERS, VALID_NEXT_CHARACTERS,
    auto_deobfuscate_identifiers, limit_same_chars,
};

use std::collections::{HashMap, HashSet};

/// Identifiers deobfuscation state (Java
/// `IdentifiersDeobfuscation` instance fields).
#[derive(Debug, Default)]
pub struct IdentifiersDeobfuscation {
    /// All variable names (Java
    /// `allVariableNamesStr`, :91).
    pub all_variable_names_str: HashSet<String>,
    /// Type counts (Java `typeCounts`, :96).
    pub type_counts: HashMap<String, i32>,
}

impl IdentifiersDeobfuscation {
    /// Fresh state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            all_variable_names_str: HashSet::new(),
            type_counts: HashMap::new(),
        }
    }
}

/// Clears the printable-name caches (Java static
/// `clearCache`, :941-944; exposed from `print`).
pub fn clear_cache() {
    print::clear_cache();
}

// Re-exported at the module path for callers
// (Java statics live on the class).
pub use valid::{is_reserved_word, is_reserved_word2, is_valid_name};
