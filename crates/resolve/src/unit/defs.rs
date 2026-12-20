//! Typed definition metadata (S5 `Defs` group): every top-level
//! name a unit declares, knows, or announces, as one ordered list
//! of [`Definition`]s tagged by [`DefKind`]. Replaces the former
//! parallel `definitions`/`defined_classes`/`mxml_known_defs`/
//! `extra_classes`/`mixins` vectors.

use flex_ids::{QName, UnitId};
use serde::{Deserialize, Serialize};

/// Which declaration list a [`Definition`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefKind {
    /// Declared top-level definition (feeds the inheritance graph).
    TopLevel,
    /// Parse-time class census entry (`(package, short)` pair).
    DefinedClass,
    /// Definition name known at `parse1` (SWC seeds).
    KnownDef,
    /// `[Frame(...)]` extra class (link root of the frame export).
    ExtraClass,
    /// `[Mixin]` class (loader `info()` mixin list).
    Mixin,
}

/// One declared/known/announced name with its defining unit
/// (`source` is the unit that recorded it, stamped by the driver;
/// `None` for units built outside a driver compile).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Definition {
    pub qname: QName,
    pub kind: DefKind,
    pub source: Option<UnitId>,
}

impl Definition {
    #[must_use]
    pub fn new(qname: QName, kind: DefKind, source: Option<UnitId>) -> Self {
        Self {
            qname,
            kind,
            source,
        }
    }
}

/// Definition-side unit metadata: one ordered list, kinds filter
/// the historical per-list views.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Defs {
    /// Owning unit id (driver-stamped; see
    /// `CompilationUnit::stamp_unit_id`).
    pub owner: Option<UnitId>,
    pub list: Vec<Definition>,
}

impl Defs {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `qname` under `kind` once (per-kind dedup, mirroring
    /// the former per-list `add_*` helpers).
    pub fn add(&mut self, qname: QName, kind: DefKind) {
        if self.contains(qname, kind) {
            return;
        }
        self.list.push(Definition::new(qname, kind, self.owner));
    }

    /// Record a declared top-level definition once.
    pub fn add_top_level(&mut self, qname: QName) {
        self.add(qname, DefKind::TopLevel);
    }

    /// Record a mixin class once (mirrors `CompilationUnit.mixins`).
    pub fn add_mixin(&mut self, qname: QName) {
        self.add(qname, DefKind::Mixin);
    }

    /// Record an extra (frame) class once.
    pub fn add_extra_class(&mut self, qname: QName) {
        self.add(qname, DefKind::ExtraClass);
    }

    /// Record a `parse1`-known definition once.
    pub fn add_known_def(&mut self, qname: QName) {
        self.add(qname, DefKind::KnownDef);
    }

    /// Replace the defined-class census (generate-time record):
    /// other kinds keep their recorded positions, census entries
    /// append in program order.
    pub fn replace_defined_classes(&mut self, classes: Vec<QName>) {
        self.retain_kindless(DefKind::DefinedClass);
        for qname in classes {
            self.list
                .push(Definition::new(qname, DefKind::DefinedClass, self.owner));
        }
    }

    /// Replace every entry of `kind` with `names` (prologue replay).
    pub fn replace_kind(&mut self, kind: DefKind, names: Vec<QName>) {
        self.retain_kindless(kind);
        for qname in names {
            self.list.push(Definition::new(qname, kind, self.owner));
        }
    }

    fn retain_kindless(&mut self, kind: DefKind) {
        self.list.retain(|def| def.kind != kind);
    }

    #[must_use]
    pub fn contains(&self, qname: QName, kind: DefKind) -> bool {
        self.list
            .iter()
            .any(|def| def.qname == qname && def.kind == kind)
    }

    fn of_kind(&self, kind: DefKind) -> impl Iterator<Item = QName> + '_ {
        self.list
            .iter()
            .filter(move |def| def.kind == kind)
            .map(|def| def.qname)
    }

    /// Declared top-level definitions, in recorded order.
    pub fn definitions(&self) -> impl Iterator<Item = QName> + '_ {
        self.of_kind(DefKind::TopLevel)
    }

    /// Defined-class census entries, in recorded order.
    pub fn defined_classes(&self) -> impl Iterator<Item = QName> + '_ {
        self.of_kind(DefKind::DefinedClass)
    }

    /// `parse1`-known definitions (SWC seeds), in recorded order.
    pub fn known_defs(&self) -> impl Iterator<Item = QName> + '_ {
        self.of_kind(DefKind::KnownDef)
    }

    /// `[Frame(...)]` extra classes, in recorded order.
    pub fn extra_classes(&self) -> impl Iterator<Item = QName> + '_ {
        self.of_kind(DefKind::ExtraClass)
    }

    /// `[Mixin]` classes, in recorded order.
    pub fn mixins(&self) -> impl Iterator<Item = QName> + '_ {
        self.of_kind(DefKind::Mixin)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Definition> {
        self.list.iter()
    }
}

impl<'a> IntoIterator for &'a Defs {
    type Item = &'a Definition;
    type IntoIter = std::slice::Iter<'a, Definition>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}
