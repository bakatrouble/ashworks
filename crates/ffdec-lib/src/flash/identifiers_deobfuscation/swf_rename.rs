// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF-level identifier renaming (FLEX-280
//! layer 1, Java parity): the driver of Java
//! `SWF.deobfuscateAS3Identifiers`
//! (`flash/SWF.java:4295-4346`) +
//! `ABC.deobfuscateIdentifiers`
//! (`flash/abc/ABC.java:787-876`) over the
//! `AVM2Deobfuscation` rules
//! (`flash/abc/avm2/AVM2Deobfuscation.java:101-326`).
//! One name map is applied at load to the
//! in-memory model (constant pools, multinames,
//! namespaces, symbol classes, place objects);
//! input SWF bytes are never mutated and exports
//! are unchanged when the option is off.
//! Layer 2 (`Heuristic`) seeds candidates from
//! `super::heuristic_names` (numbered fallback).
//!
//! Divergences from Java: `RANDOMWORD` is
//! deterministic here (fixed-seed LCG, Java
//! `fooString` shape,
//! `IdentifiersDeobfuscation.java:318-335`;
//! Java's clock-seeded `java.util.Random` is not
//! reproducible); generated-name collisions and
//! `getNextId` counters are SWF-wide (Java checks
//! the owning ABC and counts per ABC,
//! `AVM2Deobfuscation.java:161-188` — wider only
//! skips candidates / shifts suffixes in
//! multi-ABC files); place instance names use
//! AVM2 validity (Java's instance pass,
//! `SWF.java:4338`, uses Unicode validity).

use crate::flash::abc::rename_type::RenameType;
use crate::flash::identifiers_deobfuscation::valid::is_reserved_word2;

/// Valid first characters (Java
/// `VALID_FIRST_CHARACTERS`, `AVM2Deobfuscation.java:47`).
pub const VALID_FIRST_CHARACTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_$";
/// Valid next characters (Java :52).
pub const VALID_NEXT_CHARACTERS: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_$0123456789";
/// Extra namespace characters (Java :57).
pub const VALID_NS_CHARACTERS: &str = ".:";

/// AVM2 name validity on plain text (Java
/// `isValidName`, :254-288).
#[must_use]
pub fn is_valid_avm2_name(text: &str) -> bool {
    if is_reserved_word2(text) || text.chars().any(|c| (c as u32) > 127) {
        return false;
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if VALID_FIRST_CHARACTERS.contains(first) => {}
        _ => return false,
    }
    chars.all(|c| VALID_NEXT_CHARACTERS.contains(c))
}

/// Package-part validity (Java `isValidNSPart`,
/// :101-129; empty allowed).
#[must_use]
pub fn is_valid_ns_part_text(text: &str) -> bool {
    if is_reserved_word2(text) || text.chars().any(|c| (c as u32) > 127) {
        return false;
    }
    if text.is_empty() {
        return true;
    }
    text.chars()
        .next()
        .is_some_and(|c| VALID_FIRST_CHARACTERS.contains(c))
        && text.chars().all(|c| {
            VALID_FIRST_CHARACTERS.contains(c)
                || VALID_NEXT_CHARACTERS.contains(c)
                || VALID_NS_CHARACTERS.contains(c)
        })
}

/// Package-string validity (Java
/// `isValidPackageName`, :196-205 + built-ins).
#[must_use]
pub fn is_valid_package_name_text(text: &str) -> bool {
    text == "http://www.adobe.com/2006/actionscript/flash/proxy"
        || text == "http://adobe.com/AS3/2006/builtin"
        || is_valid_ns_part_text(text)
}

/// Rename strategy (CLI/lib option).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentifierRenameMode {
    /// Java `RenameType.TYPENUMBER`.
    TypeNumber,
    /// Java `RenameType.RANDOMWORD` (deterministic here).
    RandomWord,
    /// Heuristic readable names (layer 2).
    Heuristic,
}

impl IdentifierRenameMode {
    /// Parses `typenumber` | `randomword` |
    /// `heuristic` (case-insensitive; Java CLI
    /// spelling `typeNumber|randomWord`).
    #[must_use]
    pub fn from_cli_name(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "typenumber" => Some(Self::TypeNumber),
            "randomword" => Some(Self::RandomWord),
            "heuristic" => Some(Self::Heuristic),
            _ => None,
        }
    }

    /// Generator fallback type (heuristic -> numbered).
    #[must_use]
    pub const fn rename_type(self) -> RenameType {
        match self {
            Self::RandomWord => RenameType::RandomWord,
            Self::TypeNumber | Self::Heuristic => RenameType::TypeNumber,
        }
    }
}

/// Applied rename map in application order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenameReport {
    /// `(original, replacement)` pairs.
    pub mappings: Vec<(String, String)>,
}

impl RenameReport {
    /// Whether nothing was renamed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    /// Number of renamed originals.
    #[must_use]
    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    /// JSON object for `--rename-map` files
    /// (`{"old":"new",...}`, control chars as
    /// `\u00XX`).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (index, (old, new)) in self.mappings.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&json_escape(old));
            out.push(':');
            out.push_str(&json_escape(new));
        }
        out.push('}');
        out
    }
}

/// JSON string literal.
fn json_escape(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Renames invalid identifiers in `swf` in
/// place (decoded model only) through one
/// consistent map; returns the applied mapping.
/// Opt-in: untouched unless called.
#[must_use]
pub fn rename_swf_identifiers(
    swf: &mut crate::flash::swf::Swf,
    mode: IdentifierRenameMode,
) -> RenameReport {
    super::rename_driver::rename(&mut Renamer::new(swf, mode), swf)
}

/// Shared rename state (one map per SWF).
pub(super) struct Renamer {
    /// Selected mode.
    pub(super) mode: IdentifierRenameMode,
    /// Original text -> replacement.
    pub(super) names: std::collections::HashMap<String, String>,
    /// Report pairs in application order.
    pub(super) report: Vec<(String, String)>,
    /// `getNextId` counters by usage type.
    pub(super) type_counts: std::collections::HashMap<String, i32>,
    /// Existing + assigned strings (collisions).
    pub(super) taken: std::collections::HashSet<String>,
    /// Deterministic LCG state.
    pub(super) rng_state: u64,
    /// Layer-2 hints by original text.
    pub(super) hints: std::collections::HashMap<String, String>,
}

impl Renamer {
    /// Fresh state over `swf` (hints only in
    /// heuristic mode).
    pub(super) fn new(swf: &crate::flash::swf::Swf, mode: IdentifierRenameMode) -> Self {
        Self {
            mode,
            names: std::collections::HashMap::new(),
            report: Vec::new(),
            type_counts: std::collections::HashMap::new(),
            taken: std::collections::HashSet::new(),
            rng_state: 0x5DEE_CE66D,
            hints: if mode == IdentifierRenameMode::Heuristic {
                super::heuristic_names::collect_hints(swf)
            } else {
                std::collections::HashMap::new()
            },
        }
    }

    /// Records one mapping.
    pub(super) fn record(&mut self, original: &str, replacement: &str) {
        self.names
            .insert(original.to_string(), replacement.to_string());
        self.report
            .push((original.to_string(), replacement.to_string()));
    }
}
