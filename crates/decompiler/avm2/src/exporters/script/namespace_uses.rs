// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `NamespaceUses.java` (`undeclared`
//! LinkedHashMap as insertion-ordered pairs).

/// Namespace uses collected while parsing
/// dependencies (Java `NamespaceUses`).
#[derive(Debug, Clone, Default)]
pub struct NamespaceUses {
    /// Declared namespace names (Java `names`).
    pub names: Vec<String>,
    /// Undeclared uri -> open-namespace pairs
    /// (Java `undeclared` LinkedHashMap).
    pub undeclared: Vec<(String, bool)>,
    /// Whether undeclared uses are collected
    /// (Java `collectUndeclared`).
    pub collect_undeclared: bool,
}

impl NamespaceUses {
    /// Constructs namespace uses (Java ctor).
    #[must_use]
    pub const fn new(names: Vec<String>, collect_undeclared: bool) -> Self {
        Self {
            names,
            undeclared: Vec::new(),
            collect_undeclared,
        }
    }

    /// Adds a name if absent (Java `add`).
    pub fn add(&mut self, name: &str) {
        if !self.names.iter().any(|existing| existing == name) {
            self.names.push(name.to_string());
        }
    }

    /// Merges an undeclared entry with OR
    /// semantics (Java `Map.merge` with
    /// `(old, new) -> old || new`).
    pub fn merge_undeclared(&mut self, uri: &str, open: bool) {
        if let Some(entry) = self
            .undeclared
            .iter_mut()
            .find(|(existing, _)| existing == uri)
        {
            entry.1 |= open;
        } else {
            self.undeclared.push((uri.to_string(), open));
        }
    }
}
