//! Cross-unit class census: what the driver knows about classes defined
//! in *other* units of the same compilation (the reference joint compile
//! resolves every file against every other file's declarations). The
//! driver fills [`ClassCensus`] rows at parse time and hands the emitter
//! an [`ExternalClasses`] table so dynamic-receiver checks (`d.extra` on
//! a `dynamic` class from another file) resolve exactly like same-file
//! ones.

use ash_asc_semantics::typed::ClassFact;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One class/interface defined by a unit: dotted name, `dynamic` flag,
/// printed direct base (raw text, mirroring the same-file base index),
/// and declared member names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassCensus {
    pub dotted: String,
    pub dynamic: bool,
    pub base: Option<String>,
    pub members: HashSet<String>,
    /// Whether the row names an interface (member accesses on
    /// interface-typed receivers resolve in the declaring interface's
    /// namespace).
    pub interface: bool,
    /// Printed direct base interfaces (interfaces only; raw text,
    /// resolved against the same-compilation index at query time).
    pub iface_bases: Vec<String>,
}

/// Package-level classes/interfaces a program defines, from
/// semantics class facts (censuses slice): the
/// package-scoped subset of the facts, in fact order. Replaces the
/// former AST-walk `refs::defined_classes`.
#[must_use]
pub fn defined_classes_from_facts(facts: &[ClassFact]) -> Vec<ash_ids::QName> {
    facts
        .iter()
        .filter(|fact| !fact.outside_package)
        .map(|fact| ash_ids::QName::from_parts(&fact.package, &fact.short))
        .collect()
}

/// Census rows from semantics class facts (R5
/// cross_refs slice): packaged definitions only
/// (outside-`package` definitions never enter the cross-unit
/// census), in fact order. Replaces the former AST-walk census.
#[must_use]
pub fn class_census_from_facts(facts: &[ClassFact]) -> Vec<ClassCensus> {
    facts
        .iter()
        .filter(|fact| !fact.outside_package)
        .map(|fact| ClassCensus {
            dotted: fact.dotted.clone(),
            dynamic: fact.is_dynamic,
            base: fact.base.clone(),
            members: fact
                .members
                .iter()
                .map(|member| member.name.clone())
                .collect(),
            interface: fact.is_interface,
            iface_bases: fact.iface_bases.clone(),
        })
        .collect()
}

/// Driver-supplied view of same-compilation classes from other units,
/// consulted when a member access's receiver type names a class this
/// unit does not define.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalClasses {
    /// Dotted names of `dynamic` classes.
    pub dynamic: HashSet<String>,
    /// Dotted name → declared member names.
    pub members: HashMap<String, HashSet<String>>,
    /// Dotted name → printed direct base (`None` = implicit `Object`).
    pub bases: HashMap<String, Option<String>>,
    /// Dotted names of interfaces defined by other units.
    pub interfaces: HashSet<String>,
    /// Interface dotted name → printed direct base interfaces (raw
    /// text, resolved against the same-compilation index at query
    /// time).
    pub iface_bases: HashMap<String, Vec<String>>,
    /// Dotted names other units of the compilation reference
    /// (explicit imports, dotted and same-package references): a
    /// bare name two units agree on through a wildcard import
    /// resolves against this census when no library chain source
    /// covers it (hermetic compiles without SDK chains).
    pub referenced: HashSet<String>,
}

impl ExternalClasses {
    /// Merge census rows from every unit of the compilation.
    #[must_use]
    pub fn from_censuses(rows: impl IntoIterator<Item = ClassCensus>) -> Self {
        let mut out = Self::default();
        for row in rows {
            if row.dynamic {
                out.dynamic.insert(row.dotted.clone());
            }
            out.members
                .entry(row.dotted.clone())
                .or_default()
                .extend(row.members);
            if row.interface {
                out.interfaces.insert(row.dotted.clone());
                out.iface_bases
                    .entry(row.dotted.clone())
                    .or_default()
                    .extend(row.iface_bases);
            }
            out.bases.entry(row.dotted).or_insert(row.base);
        }
        out
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dynamic.is_empty()
            && self.members.is_empty()
            && self.bases.is_empty()
            && self.interfaces.is_empty()
            && self.iface_bases.is_empty()
    }
}

impl super::Emitter<'_> {
    /// Supply the cross-unit class table (see [`ExternalClasses`]): the
    /// driver fills it from every unit's parse-time census before
    /// `generate`, mirroring the reference joint compile.
    pub fn set_external_classes(&mut self, ext: std::sync::Arc<ExternalClasses>) {
        self.ext_classes = ext;
    }
}
