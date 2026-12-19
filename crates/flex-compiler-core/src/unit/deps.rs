//! Typed dependency metadata (S5 `Deps` group): the parsed
//! dependency list with catalog category kinds, the
//! forward-reference census sets, placeholder package slots, and
//! the implements-entry ordinal signal.

use flex_ids::{DepKinds, QName, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::CompilationUnit;

/// One QName dependency with its catalog category set
/// (`i`/`n`/`s`/`e` union; [`DepKinds::NONE`] = unclassified).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub name: QName,
    pub kind: DepKinds,
}

impl Dependency {
    #[must_use]
    pub fn new(name: QName, kind: DepKinds) -> Self {
        Self { name, kind }
    }
}

/// Dependency-side unit metadata. Replaces the former parallel
/// `dependencies`/`dependency_kinds` vectors plus the census sets.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deps {
    /// QName dependencies discovered by resolve steps, in
    /// first-recorded order (kind sets union on re-add).
    pub list: Vec<Dependency>,
    /// Identifier-like names referenced (forward-reference census).
    pub referenced: HashSet<QName>,
    /// Placeholder class slots (filled by the driver before
    /// `generate`): classes other units reach before definition.
    pub placeholders: Vec<QName>,
    /// Short interface names implemented by this unit's classes, in
    /// declaration entry order (the ordinal signal in
    /// `implements_entry_ordinal` indexes this list).
    pub implements: Vec<Symbol>,
    /// First interface-defining unit with an `i`/`s` edge from an
    /// earlier unit.
    pub interface_first_dep: bool,
    /// Ordinal of this unit's `implements` entries (0 = first/only
    /// entry per interface name; see `implements.rs`).
    pub implements_entry_ordinal: usize,
}

impl Deps {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a dependency once (mirrors `DependencyGraph` edge dedup).
    pub fn add(&mut self, name: QName) {
        self.add_kinded(name, DepKinds::NONE);
    }

    /// Record a dependency with its catalog categories once. Java
    /// keeps independent per-category sets, so a name used in
    /// several categories accumulates every code; a later
    /// classified add unions onto an unclassified entry.
    pub fn add_kinded(&mut self, name: QName, kind: DepKinds) {
        if let Some(dep) = self.list.iter_mut().find(|dep| dep.name == name) {
            dep.kind = dep.kind.union(kind);
            return;
        }
        self.list.push(Dependency::new(name, kind));
    }

    /// Retain dependencies matching `keep`.
    pub fn retain(&mut self, mut keep: impl FnMut(&QName) -> bool) {
        self.list.retain(|dep| keep(&dep.name));
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Dependency> {
        self.list.iter()
    }

    /// Dependency names in recorded order.
    pub fn names(&self) -> impl Iterator<Item = QName> + '_ {
        self.list.iter().map(|dep| dep.name)
    }

    /// Whether `name` is recorded (kind ignored).
    #[must_use]
    pub fn contains_name(&self, name: &QName) -> bool {
        self.list.iter().any(|dep| &dep.name == name)
    }
}

impl<'a> IntoIterator for &'a Deps {
    type Item = &'a Dependency;
    type IntoIter = std::slice::Iter<'a, Dependency>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

/// Mark `units[idx]` as the compile's first interface dependency
/// (only the first such unit): it defines an interface an
/// already-generated unit (`generated_before`) edges to with `i`/`s`.
pub(crate) fn mark_first_interface_dep(
    units: &mut [CompilationUnit],
    idx: usize,
    generated_before: &[bool],
) {
    if units.iter().any(|unit| unit.deps.interface_first_dep) {
        return;
    }
    let ifaces: Vec<QName> = units[idx]
        .class_census
        .iter()
        .filter(|row| row.interface)
        .map(|row| QName::parse_any(&row.dotted))
        .collect();
    if ifaces.is_empty() {
        return;
    }
    let hit = units.iter().enumerate().any(|(other_idx, other)| {
        other_idx != idx
            && generated_before[other_idx]
            && other.deps.list.iter().any(|dep| {
                (dep.kind.contains(DepKinds::INHERITANCE) || dep.kind.contains(DepKinds::SIGNATURE))
                    && ifaces.contains(&dep.name)
            })
    });
    if hit {
        units[idx].deps.interface_first_dep = true;
    }
}
