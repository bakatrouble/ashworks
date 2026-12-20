// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.types.traits`
//! (`Traits` list + `TraitType` classification
//! over in-tree `ash_abc_core::structured::Trait`; the
//! in-tree `Abc`/`Instance`/`Class`/`Script`
//! records hold `Vec<Trait>` directly).
//!
//! Documented deferrals: `delete` (Java sets a
//! `deleted` flag on FFDec trait objects; the
//! in-tree trait has no such field),
//! `removeTraps`/`getDependencies`/`getMethodInfos`
//! (need the ABC/`AbcIndexing` ports), the
//! `toString(abc, fqn)` overload (needs FFDec
//! trait file offsets/bytes), and the
//! `convert(...)` family (needs
//! `AVM2SourceGenerator`).

pub mod trait_convert;
pub mod trait_type;

use core::fmt;

use ash_abc_core::structured::Trait;

pub use trait_type::TraitType;

/// Trait list (Java `Traits.traits`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traits {
    /// The traits (Java `public List<Trait> traits`).
    pub traits: Vec<Trait>,
}

impl Traits {
    /// New empty list (Java `Traits()`).
    #[must_use]
    pub fn new() -> Self {
        Self { traits: Vec::new() }
    }

    /// New list with capacity (Java
    /// `Traits(int)`).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            traits: Vec::with_capacity(capacity),
        }
    }

    /// Adds a trait, returning its index (Java
    /// `addTrait`).
    pub fn add_trait(&mut self, trait_: Trait) -> usize {
        self.traits.push(trait_);
        self.traits.len() - 1
    }

    /// Number of traits.
    #[must_use]
    pub fn len(&self) -> usize {
        self.traits.len()
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.traits.is_empty()
    }
}

impl fmt::Display for Traits {
    /// Java `Traits.toString()`: per-trait debug
    /// strings joined with `\r\n`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut result = String::new();
        for (index, trait_) in self.traits.iter().enumerate() {
            if index > 0 {
                result.push_str("\r\n");
            }
            result.push_str(&trait_debug_string(trait_));
        }
        f.write_str(&result)
    }
}

/// Java `Trait.toString()`:
/// `name_index=<n> kind=<kindType> metadata=<ints>`.
/// Documented deviation: a missing metadata list
/// renders `[]` (Java would NPE in
/// `Helper.intArrToString`).
fn trait_debug_string(trait_: &Trait) -> String {
    let metadata = match &trait_.metadata {
        Some(values) => {
            let mut rendered = String::from("[");
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    rendered.push(',');
                }
                rendered.push_str(&value.to_string());
            }
            rendered.push(']');
            rendered
        }
        None => String::from("[]"),
    };
    format!(
        "name_index={} kind={} metadata={}",
        trait_.name,
        trait_.tag(),
        metadata
    )
}
