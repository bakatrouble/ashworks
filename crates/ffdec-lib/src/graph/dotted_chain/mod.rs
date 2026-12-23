// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.DottedChain` (split: core and
//! parsing here, raw-string form in `dotted_chain::string_form`).
//!
//! Java statics (`BOOLEAN`, `EMPTY`, ...) become associated
//! functions returning fresh chains (Java shares the mutable
//! instances; chains are treated immutably by callers). The
//! SWF-dependent methods (`parsePrintable`, `toFilePath`,
//! `toPrintableString`) landed with the
//! IdentifiersDeobfuscation slice (6e-93).

pub mod string_form;

pub(crate) use string_form::java_string_hash;

use std::cmp::Ordering;

/// One part of a dotted chain (Java inner class `PathPart`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DottedChainSegment {
    /// Part name (Java `name`).
    pub name: String,
    /// Whether this part is an attribute (`@name`) (Java `attribute`).
    pub attribute: bool,
    /// Namespace suffix, e.g. `#2` (Java `namespaceSuffix`).
    pub namespace_suffix: String,
}

impl DottedChainSegment {
    /// Constructs a path part (Java `PathPart` constructor).
    pub fn new(
        name: impl Into<String>,
        attribute: bool,
        namespace_suffix: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            attribute,
            namespace_suffix: namespace_suffix.into(),
        }
    }
}

/// Splits a trailing `#<digits>` namespace suffix (Java
/// `NAME_PATTERN = .*#[0-9]+$`, greedy to the last `#`).
fn split_suffix(part: &str) -> (&str, &str) {
    if let Some(hash) = part.rfind('#') {
        let suffix = &part[hash..];
        let digits = &suffix[1..];
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return (&part[..hash], suffix);
        }
    }
    (part, "")
}

/// Dotted chain: names separated by dots (Java `DottedChain`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DottedChain {
    parts: Vec<DottedChainSegment>,
}

impl Default for DottedChain {
    fn default() -> Self {
        Self::top_level()
    }
}

impl DottedChain {
    /// `UNBOUNDED` = `["*"]`.
    #[must_use]
    pub fn unbounded() -> Self {
        Self::from_parts(&["*"])
    }

    /// `TOPLEVEL` / `EMPTY` = `[]`.
    #[must_use]
    pub fn top_level() -> Self {
        Self { parts: Vec::new() }
    }

    /// `EMPTY` (alias of top-level, Java).
    #[must_use]
    pub fn empty() -> Self {
        Self::top_level()
    }

    /// `BOOLEAN` chain.
    #[must_use]
    pub fn boolean() -> Self {
        Self::from_parts(&["Boolean"])
    }

    /// `STRING` chain.
    #[must_use]
    pub fn string() -> Self {
        Self::from_parts(&["String"])
    }

    /// `ARRAY` chain.
    #[must_use]
    pub fn array() -> Self {
        Self::from_parts(&["Array"])
    }

    /// `NUMBER` chain.
    #[must_use]
    pub fn number() -> Self {
        Self::from_parts(&["Number"])
    }

    /// `DECIMAL` chain.
    #[must_use]
    pub fn decimal() -> Self {
        Self::from_parts(&["decimal"])
    }

    /// `OBJECT` chain.
    #[must_use]
    pub fn object() -> Self {
        Self::from_parts(&["Object"])
    }

    /// `INT` chain.
    #[must_use]
    pub fn int() -> Self {
        Self::from_parts(&["int"])
    }

    /// `UINT` chain.
    #[must_use]
    pub fn uint() -> Self {
        Self::from_parts(&["uint"])
    }

    /// `UNDEFINED` chain.
    #[must_use]
    pub fn undefined() -> Self {
        Self::from_parts(&["Undefined"])
    }

    /// `XML` chain.
    #[must_use]
    pub fn xml() -> Self {
        Self::from_parts(&["XML"])
    }

    /// `NULL` chain.
    #[must_use]
    pub fn null() -> Self {
        Self::from_parts(&["null"])
    }

    /// `FUNCTION` chain.
    #[must_use]
    pub fn function() -> Self {
        Self::from_parts(&["Function"])
    }

    /// `VOID` chain.
    #[must_use]
    pub fn void() -> Self {
        Self::from_parts(&["void"])
    }

    /// `NAMESPACE` chain.
    #[must_use]
    pub fn namespace() -> Self {
        Self::from_parts(&["Namespace"])
    }

    /// `ALL` = `["*"]`.
    #[must_use]
    pub fn all() -> Self {
        Self::unbounded()
    }

    /// Constructs a chain (Java private `DottedChain()` then set
    /// parts / `DottedChain(String[])`).
    #[must_use]
    pub fn from_parts(parts: &[&str]) -> Self {
        Self {
            parts: parts
                .iter()
                .map(|part| DottedChainSegment::new(*part, false, ""))
                .collect(),
        }
    }

    /// Constructs a chain from string parts (Java
    /// `DottedChain(List<String>)`).
    #[must_use]
    pub fn from_string_parts(parts: &[String]) -> Self {
        Self {
            parts: parts
                .iter()
                .map(|part| DottedChainSegment::new(part.clone(), false, ""))
                .collect(),
        }
    }

    /// Constructs a chain with attributes and namespace suffixes
    /// (Java `DottedChain(boolean[], String[], String[])`).
    #[must_use]
    pub fn from_attributed(
        attributes: &[bool],
        parts: &[&str],
        namespace_suffixes: &[&str],
    ) -> Self {
        Self {
            parts: attributes
                .iter()
                .enumerate()
                .map(|(i, attribute)| {
                    DottedChainSegment::new(parts[i], *attribute, namespace_suffixes[i])
                })
                .collect(),
        }
    }

    /// Parts of the chain (Java `parts`).
    #[must_use]
    pub fn parts(&self) -> &[DottedChainSegment] {
        &self.parts
    }

    /// Parses a dotted chain without suffix handling (Java
    /// `parseNoSuffix`); `None` -> EMPTY, `""` -> TOPLEVEL.
    #[must_use]
    pub fn parse_no_suffix(name: Option<&str>) -> Self {
        match name {
            None => Self::empty(),
            Some("") => Self::top_level(),
            Some(name) => Self {
                parts: name
                    .split('.')
                    .map(|part| DottedChainSegment::new(part, false, ""))
                    .collect(),
            },
        }
    }

    /// Parses a dotted chain splitting `#<digits>` namespace
    /// suffixes (Java `parseWithSuffix`).
    #[must_use]
    pub fn parse_with_suffix(name: Option<&str>) -> Self {
        match name {
            None => Self::empty(),
            Some("") => Self::top_level(),
            Some(name) => Self {
                parts: name
                    .split('.')
                    .map(|part| {
                        let (plain, suffix) = split_suffix(part);
                        DottedChainSegment::new(plain, false, suffix)
                    })
                    .collect(),
            },
        }
    }

    /// Namespace suffix of the part at `index` (Java
    /// `getNamespaceSuffix`).
    #[must_use]
    pub fn get_namespace_suffix(&self, index: usize) -> &str {
        &self.parts[index].namespace_suffix
    }

    /// Last namespace suffix, `""` when empty (Java
    /// `getLastNamespaceSuffix`).
    #[must_use]
    pub fn get_last_namespace_suffix(&self) -> &str {
        self.parts
            .last()
            .map_or("", |part| part.namespace_suffix.as_str())
    }

    /// Whether this chain is top-level (Java `isTopLevel`).
    #[must_use]
    pub fn is_top_level(&self) -> bool {
        self.parts.is_empty()
    }

    /// Whether this chain is empty (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Number of parts (Java `size()`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// Part name at `index` (Java `get(int)`; panics out of bounds).
    #[must_use]
    pub fn get(&self, index: usize) -> &str {
        &self.parts[index].name
    }

    /// String parts as a list (Java `getStringParts()`).
    #[must_use]
    pub fn get_string_parts(&self) -> Vec<String> {
        self.parts.iter().map(|part| part.name.clone()).collect()
    }

    /// Whether the part at `index` is an attribute (Java
    /// `isAttribute`).
    #[must_use]
    pub fn is_attribute(&self, index: usize) -> bool {
        self.parts[index].attribute
    }

    /// Sub-chain of the first `count` parts (Java `subChain`).
    #[must_use]
    pub fn sub_chain(&self, count: usize) -> Self {
        Self {
            parts: self.parts[..count].to_vec(),
        }
    }

    /// Last part name, `""` when empty (Java `getLast`).
    #[must_use]
    pub fn get_last(&self) -> &str {
        self.parts.last().map_or("", |part| part.name.as_str())
    }

    /// Whether the last part is an attribute (Java `isLastAttribute`).
    #[must_use]
    pub fn is_last_attribute(&self) -> bool {
        self.parts.last().is_some_and(|part| part.attribute)
    }

    /// Chain without the last part (Java `getWithoutLast`).
    #[must_use]
    pub fn get_without_last(&self) -> Self {
        if self.parts.len() < 2 {
            return Self::top_level();
        }
        self.sub_chain(self.parts.len() - 1)
    }

    /// Adds a part, splitting a `#<digits>` suffix (Java
    /// `addWithSuffix`). A `None` name returns a copy (Java null
    /// check).
    #[must_use]
    pub fn add_with_suffix(&self, name: Option<&str>) -> Self {
        match name {
            None => self.clone(),
            Some(name) => {
                let (plain, suffix) = split_suffix(name);
                self.add(false, plain, suffix)
            }
        }
    }

    /// Adds a part (Java `add(String, String)`).
    #[must_use]
    pub fn add(&self, attribute: bool, name: &str, namespace_suffix: &str) -> Self {
        let mut parts = self.parts.clone();
        parts.push(DottedChainSegment::new(name, attribute, namespace_suffix));
        Self { parts }
    }

    /// Adds a part with empty suffix and no attribute (Java
    /// convenience used by model items).
    #[must_use]
    pub fn add_plain(&self, name: &str) -> Self {
        self.add(false, name, "")
    }

    /// Adds a prefix part (Java `preAdd`).
    #[must_use]
    pub fn pre_add(&self, attribute: bool, name: &str, namespace_suffix: &str) -> Self {
        let mut parts = vec![DottedChainSegment::new(name, attribute, namespace_suffix)];
        parts.extend(self.parts.iter().cloned());
        Self { parts }
    }

    /// Ordering by raw string (Java `compareTo`).
    #[must_use]
    pub fn compare_to(&self, other: &Self) -> Ordering {
        self.to_raw_string().cmp(&other.to_raw_string())
    }
}
