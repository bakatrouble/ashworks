// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated-namespace alias state for script declarations.

use std::collections::HashMap;

use crate::graph::dotted_chain::DottedChain;

/// Generated namespace aliases (port of the
/// `GraphTextWriter.generatedNamespaces` slice used by
/// `Trait.writeImports` and the AS3 exporter tail).
#[derive(Debug, Clone, Default)]
pub struct GeneratedNamespaces {
    map: HashMap<String, DottedChain>,
    enabled: bool,
}

impl GeneratedNamespaces {
    /// Constructs empty state (`enabled` false until a
    /// generated namespace is registered or seeded).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether alias generation is enabled.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Number of registered aliases.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether no aliases are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Looks up an alias by URI.
    #[must_use]
    pub fn get(&self, uri: &str) -> Option<&DottedChain> {
        self.map.get(uri)
    }

    /// Inserts an alias, enabling generation.
    pub fn insert(&mut self, uri: String, chain: DottedChain) {
        self.enabled = true;
        self.map.insert(uri, chain);
    }

    /// Enables generation without adding an alias.
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Iterates registered aliases.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &DottedChain)> {
        self.map.iter()
    }

    /// Seeds the map and enables generation (writer copy-in).
    pub fn set_all(&mut self, map: HashMap<String, DottedChain>) {
        self.map = map;
        self.enabled = true;
    }

    /// Merges aliases from another map (conversion carry).
    pub fn extend(&mut self, other: &HashMap<String, DottedChain>) {
        if !other.is_empty() {
            self.enabled = true;
        }
        for (key, value) in other {
            self.map.insert(key.clone(), value.clone());
        }
    }

    /// Returns the underlying map.
    #[must_use]
    pub fn into_map(self) -> HashMap<String, DottedChain> {
        self.map
    }
}
