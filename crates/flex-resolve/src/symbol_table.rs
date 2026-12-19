//! QName → defining-source registry (`SymbolTable`) plus its
//! immutable per-stage snapshot (`SymbolIndex`).
//!
//! Mirrors `flex2.compiler.SymbolTable` (class/style lookup). The
//! driver publishes a fresh [`SymbolIndex`] after each commit phase
//! (SWC seeding, definition registration, parse1 seeding replay);
//! stage bodies that read the suffix index (`owner_def` fallback)
//! consume the snapshot lock-free. The registry map is private:
//! every mutation goes through the typed methods (`define`,
//! `set_source`, `remove_definition`), which bump a generation
//! counter; `snapshot_arc`/`publish_snapshot` rebuild the snapshot
//! exactly when the generation moved (source replacements and
//! remove+insert sequences included — published `Arc`s are never
//! mutated, so holders keep their stage view).

use flex_ids::{QName, Symbol};
use std::collections::HashMap;
use std::sync::Arc;

use crate::resolve_state::MultiName;

/// Immutable per-stage view of the definition registry: the
/// definitions map plus the trailing-component (any-package
/// suffix) index, built once at publish time.
#[derive(Debug, Default)]
pub struct SymbolIndex {
    /// Table generation this snapshot was built from.
    generation: u64,
    definitions: HashMap<QName, Symbol>,
    /// Local name → sorted `(definition, source)` pairs.
    by_local: HashMap<Symbol, Vec<(QName, Symbol)>>,
}

impl SymbolIndex {
    #[must_use]
    pub fn build(definitions: &HashMap<QName, Symbol>, generation: u64) -> Self {
        let mut by_local: HashMap<Symbol, Vec<(QName, Symbol)>> = HashMap::new();
        for (def, source) in definitions {
            by_local
                .entry(def.local())
                .or_default()
                .push((*def, *source));
        }
        for pairs in by_local.values_mut() {
            pairs.sort_by(|a, b| {
                a.0.dotted()
                    .to_string()
                    .cmp(&b.0.dotted().to_string())
                    .then_with(|| a.1.cmp(&b.1))
            });
        }
        Self {
            generation,
            definitions: definitions.clone(),
            by_local,
        }
    }

    #[must_use]
    pub fn lookup(&self, qname: &QName) -> Option<Symbol> {
        self.definitions.get(qname).copied()
    }

    #[must_use]
    pub fn definitions(&self) -> &HashMap<QName, Symbol> {
        &self.definitions
    }

    /// Defining source plus canonical dotted definition for
    /// `qname`: exact hit first, then the first any-package suffix
    /// hit in the pre-sorted bucket (smallest `(definition,
    /// source)`), mirroring the former `defs_by_local` scan.
    #[must_use]
    pub fn owner_def(&self, qname: &QName) -> Option<(String, String)> {
        if let Some(source) = self.definitions.get(qname) {
            return Some((source.to_string(), qname.dotted().to_string()));
        }
        let dotted = qname.dotted().to_string();
        let (def, location) = self.by_local.get(&qname.local())?.iter().find(|(def, _)| {
            let candidate = def.dotted().to_string();
            candidate == dotted || candidate.ends_with(&format!(".{dotted}"))
        })?;
        Some((location.to_string(), def.dotted().to_string()))
    }
}

/// QName → defining-source registry. Mirrors
/// `flex2.compiler.SymbolTable` (class/style lookup + per-compile
/// ASC data reuse slot).
#[derive(Debug)]
pub struct SymbolTable {
    /// QName → defining source. Private so every mutation flows
    /// through the generation-bumping typed methods below (the
    /// snapshot invalidation contract); read via `definitions()`.
    definitions: HashMap<QName, Symbol>,
    /// Bumped by every registry mutation; the published snapshot
    /// is stale iff its generation differs from this value.
    generation: u64,
    /// MultiName → QName promotion cache (`SymbolTable.multiNames`,
    /// `SymbolTable.java:269`); filled by the driver's
    /// `resolveMultiName` and consulted before any re-resolution
    /// (`CompilerAPI.java:3882-3889`).
    pub multi_names: HashMap<MultiName, QName>,
    /// Resource-bundle name → defining source
    /// (`SymbolTable.rbNameTable`, `SymbolTable.java:386-395`):
    /// filled by the driver's `getExtraSources` bundle arm and read
    /// by `checkResourceBundles` (`CompilerAPI.java:4382`). Later
    /// registrations overwrite earlier ones, mirroring the Java
    /// `put`.
    pub resource_bundle_sources: HashMap<Symbol, Symbol>,
    /// Immutable snapshot published by the driver after each commit
    /// phase (see module docs); interior lock so `snapshot_arc`
    /// can lazily sync a stale snapshot (direct defines outside
    /// driver commit phases) without giving up `&self` reads.
    snapshot: std::sync::RwLock<Arc<SymbolIndex>>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self {
            definitions: HashMap::new(),
            generation: 0,
            multi_names: HashMap::new(),
            resource_bundle_sources: HashMap::new(),
            snapshot: std::sync::RwLock::new(Arc::new(SymbolIndex::default())),
        }
    }
}

impl Clone for SymbolTable {
    fn clone(&self) -> Self {
        Self {
            definitions: self.definitions.clone(),
            generation: self.generation,
            multi_names: self.multi_names.clone(),
            resource_bundle_sources: self.resource_bundle_sources.clone(),
            snapshot: std::sync::RwLock::new(self.snapshot_arc()),
        }
    }
}

impl SymbolTable {
    /// Register a top-level definition; `false` on duplicate
    /// (redefinition). First registration wins via the lookup
    /// guard (allocation-free on the duplicate path).
    pub fn define(&mut self, qname: &QName, source: &str) -> bool {
        use std::collections::hash_map::Entry;
        match self.definitions.entry(*qname) {
            Entry::Vacant(e) => {
                e.insert(Symbol::intern(source));
                self.bump_generation();
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    /// Insert or replace the defining source for `qname`; returns
    /// whether the registry changed (new key or different source).
    /// The generation-bumping counterpart of `define`'s first-wins
    /// registration (cache-key hashes and snapshots observe
    /// replacements, not just size changes).
    pub fn set_source(&mut self, qname: &QName, source: &str) -> bool {
        use std::collections::hash_map::Entry;
        let source = Symbol::intern(source);
        match self.definitions.entry(*qname) {
            Entry::Vacant(e) => {
                e.insert(source);
                self.bump_generation();
                true
            }
            Entry::Occupied(mut e) => {
                if *e.get() == source {
                    false
                } else {
                    e.insert(source);
                    self.bump_generation();
                    true
                }
            }
        }
    }

    /// Remove `qname`'s registration, returning its previous
    /// source. Bumps the generation when a key was removed.
    pub fn remove_definition(&mut self, qname: &QName) -> Option<Symbol> {
        let removed = self.definitions.remove(qname);
        if removed.is_some() {
            self.bump_generation();
        }
        removed
    }

    fn bump_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// The live QName → defining-source registry (read-only; all
    /// mutation goes through the typed methods above so snapshot
    /// invalidation stays exact).
    #[must_use]
    pub fn definitions(&self) -> &HashMap<QName, Symbol> {
        &self.definitions
    }

    /// Register by dotted/colon text (boundary convenience for
    /// producers that hold name strings, e.g. SWC catalog ids).
    pub fn define_str(&mut self, qname: &str, source: &str) -> bool {
        self.define(&QName::parse_any(qname), source)
    }

    #[must_use]
    pub fn lookup(&self, qname: &QName) -> Option<Symbol> {
        self.definitions.get(qname).copied()
    }

    /// Lookup by dotted/colon text (folds merged by `QName`).
    #[must_use]
    pub fn lookup_str(&self, qname: &str) -> Option<Symbol> {
        self.lookup(&QName::parse_any(qname))
    }

    /// Publish a fresh immutable snapshot of the current
    /// definitions (driver commit phases; see module docs).
    pub fn publish_snapshot(&mut self) {
        self.sync_snapshot();
    }

    /// Rebuild the snapshot when the registry generation moved
    /// (the stale check); published `Arc`s are never mutated,
    /// so holders keep their stage view.
    fn sync_snapshot(&self) {
        {
            let guard = self
                .snapshot
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.generation == self.generation {
                return;
            }
        }
        let mut guard = self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.generation != self.generation {
            *guard = Arc::new(SymbolIndex::build(&self.definitions, self.generation));
        }
    }

    /// The current published snapshot (syncing first when stale).
    #[must_use]
    pub fn snapshot(&self) -> Arc<SymbolIndex> {
        self.snapshot_arc()
    }

    /// Clone handle to the current published snapshot (syncing
    /// first when the registry generation moved since publish).
    #[must_use]
    pub fn snapshot_arc(&self) -> Arc<SymbolIndex> {
        self.sync_snapshot();
        Arc::clone(
            &self
                .snapshot
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// `SymbolTable.perCompileData.reuse()` — drop per-pass ASC caches.
    pub fn reuse(&mut self) {}

    /// `SymbolTable.registerMultiName`
    /// (`SymbolTable.java:424-427`): cache a promotion for later phases.
    pub fn register_multi_name(&mut self, multi_name: &MultiName, qname: &QName) {
        self.multi_names.insert(multi_name.clone(), *qname);
    }

    /// `SymbolTable.isMultiNameResolved`
    /// (`SymbolTable.java:438-441`): the cached QName for a MultiName, if
    /// an earlier resolve phase promoted it.
    #[must_use]
    pub fn is_multi_name_resolved(&self, multi_name: &MultiName) -> Option<QName> {
        self.multi_names.get(multi_name).copied()
    }

    /// `SymbolTable.registerQName` (`SymbolTable.java:373-384`): record
    /// the defining source, keeping the first registration on conflict.
    /// Returns `false` when the QName was already registered.
    pub fn register_qname(&mut self, qname: &QName, source: &str) -> bool {
        self.define(qname, source)
    }

    /// `SymbolTable.findSourceByQName` (`SymbolTable.java:411-414`):
    /// the source defining `qname`, if any. Dotted and colon folds
    /// are one `QName` key here (SWC seeds and unit definitions
    /// register into the same map).
    #[must_use]
    pub fn find_source_by_qname(&self, qname: &QName) -> Option<Symbol> {
        self.lookup(qname)
    }

    /// `SymbolTable.registerResourceBundle`
    /// (`SymbolTable.java:386-395`): record the source providing a
    /// resource bundle under its bundle name, overwriting any
    /// earlier registration.
    pub fn register_resource_bundle(&mut self, rb_name: Symbol, source: &str) {
        self.resource_bundle_sources
            .insert(rb_name, Symbol::intern(source));
    }

    /// `SymbolTable.findSourceByResourceBundleName`
    /// (`SymbolTable.java:416-419`): the source registered for a
    /// resource-bundle name, if any.
    #[must_use]
    pub fn find_source_by_resource_bundle_name(&self, rb_name: Symbol) -> Option<Symbol> {
        self.resource_bundle_sources.get(&rb_name).copied()
    }
}
