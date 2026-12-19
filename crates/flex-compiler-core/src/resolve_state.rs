//! Per-unit unresolved-name state and the `SymbolTable` MultiName cache.
//!
//! Mirrors the `CompilationUnit` dependency sets and histories
//! (`CompilationUnit.java:176-195`): `inheritance`, `namespaces`, `types`
//! hold still-unresolved `MultiName`s (candidate namespace URIs plus a
//! local part), and the matching `*History` maps record each MultiName a
//! resolve phase promoted to a QName. Sub-compiler adapters populate the
//! sets (the `As3Compiler` transfer points: parse1 inheritance at
//! `As3Compiler.java:418-424`, analyze1 namespaces at `:544`, analyze2
//! types/namespaces/imports at `:606-616`); the driver's
//! `resolveInheritance`/`resolveNamespace`/`resolveType` phases
//! (`CompilerAPI.java:3127`, `:3177`, `:3561`) consume them.
//!
//! The merged, already-resolved dependency list stays on
//! [`crate::CompilationUnit::dependencies`] (kind codes `i`/`n`/`s`/`e`);
//! these sets hold only what the resolve phases still own. A resolved
//! MultiName leaves its set and joins `dependencies` with its category
//! code, exactly as Java removes the MultiName and adds the QName
//! (`CompilerAPI.java:3163-3172`, `:3213-3222`, `:3597-3606`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// An unresolved name: candidate namespace URIs plus the local part.
/// Mirrors `flex2.compiler.util.MultiName` (`namespaceURI[]` + `localPart`),
/// the form `CompilerAPI.resolveMultiName` consumes
/// (`CompilerAPI.java:3891-3892`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MultiName {
    /// Candidate namespace URIs, in the order the producing pass recorded
    /// them (imports / wildcards / own package / global `""`).
    pub namespaces: Vec<String>,
    /// The local part (`Widget` in `mx.controls.Widget`).
    pub local: String,
}

impl MultiName {
    #[must_use]
    pub fn new(namespaces: Vec<String>, local: String) -> Self {
        MultiName { namespaces, local }
    }

    /// Dotted QName for one candidate namespace (`ns.local`, bare `local`
    /// for the global namespace) — the port's dependency fold (Java's
    /// `QName(namespaceURI, localPart)` at `CompilerAPI.java:3920-3929`).
    #[must_use]
    pub fn candidate_qname(&self, namespace: &str) -> String {
        if namespace.is_empty() {
            self.local.clone()
        } else {
            format!("{namespace}.{}", self.local)
        }
    }
}

/// Java's per-category unresolved sets + resolution histories plus the
/// strict-mode import statements (`CompilationUnit.java:176-195`,
/// `:189-190`). Bundled so test literals for [`crate::CompilationUnit`]
/// grow by one field.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UnitResolveState {
    /// Unresolved `extends`/`implements` names (`unit.inheritance`).
    pub inheritance: Vec<MultiName>,
    /// Unresolved `use namespace` / `ns::` qualifier names
    /// (`unit.namespaces`).
    pub namespaces: Vec<MultiName>,
    /// Unresolved type-position names (`unit.types`).
    pub types: Vec<MultiName>,
    /// Unresolved value-position names (`unit.expressions`,
    /// `CompilationUnit.java:181-183`).
    pub expressions: Vec<MultiName>,
    /// MultiName → QName promotions, per category (`*History` maps).
    pub inheritance_history: Vec<(MultiName, String)>,
    pub namespace_history: Vec<(MultiName, String)>,
    pub type_history: Vec<(MultiName, String)>,
    pub expression_history: Vec<(MultiName, String)>,
    /// Wildcard-import packages awaiting the strict prune
    /// (`unit.importPackageStatements`, `CompilationUnit.java:189`).
    pub import_packages: Vec<String>,
    /// Explicit-import definitions awaiting the strict prune
    /// (`unit.importDefinitionStatements`, `CompilationUnit.java:190`).
    pub import_definitions: Vec<String>,
    /// MultiNames two distinct candidate QNames claimed
    /// (`AmbiguousMultiname`, `CompilerAPI.java:3936-3951`): kept
    /// unresolved in their category set, with both candidate QNames.
    pub ambiguous: Vec<(MultiName, String, String)>,
}

fn add_unique(set: &mut Vec<MultiName>, history: &[(MultiName, String)], name: MultiName) {
    // `transferDependencies` skips a name its history already promoted
    // (`As3Compiler.java:1201-1204`) and sets dedup (`Set<Name>`).
    if history.iter().any(|(seen, _)| seen == &name) || set.contains(&name) {
        return;
    }
    set.push(name);
}

impl UnitResolveState {
    /// Record an unresolved inheritance name (parse1 transfer).
    pub fn add_inheritance(&mut self, name: MultiName) {
        add_unique(&mut self.inheritance, &self.inheritance_history, name);
    }

    /// Record an unresolved namespace name (analyze1/analyze2 transfer).
    pub fn add_namespace(&mut self, name: MultiName) {
        add_unique(&mut self.namespaces, &self.namespace_history, name);
    }

    /// Record an unresolved type name (analyze2 transfer).
    pub fn add_type(&mut self, name: MultiName) {
        add_unique(&mut self.types, &self.type_history, name);
    }

    /// Record an unresolved value-position name (analyze2 transfer of
    /// the runtime-unresolved set, `As3Compiler.java:611`).
    pub fn add_expression(&mut self, name: MultiName) {
        add_unique(&mut self.expressions, &self.expression_history, name);
    }

    /// Record a wildcard-import package once (strict transfer).
    pub fn add_import_package(&mut self, package: String) {
        if !self.import_packages.contains(&package) {
            self.import_packages.push(package);
        }
    }

    /// Record an explicit-import definition once (strict transfer).
    pub fn add_import_definition(&mut self, qname: String) {
        if !self.import_definitions.contains(&qname) {
            self.import_definitions.push(qname);
        }
    }
}

/// QName → defining-source registry. Mirrors `flex2.compiler.SymbolTable`
/// (class/style lookup + per-compile ASC data reuse slot).
#[derive(Debug, Default)]
pub struct SymbolTable {
    pub definitions: HashMap<String, String>,
    /// MultiName → QName promotion cache (`SymbolTable.multiNames`,
    /// `SymbolTable.java:269`); filled by the driver's
    /// `resolveMultiName` and consulted before any re-resolution
    /// (`CompilerAPI.java:3882-3889`).
    pub multi_names: MultiNameCache,
    /// Resource-bundle name → defining source (`SymbolTable.rbNameTable`,
    /// `SymbolTable.java:386-395`): filled by the driver's
    /// `getExtraSources` bundle arm and read by `checkResourceBundles`
    /// (`CompilerAPI.java:4382`). Later registrations overwrite earlier
    /// ones, mirroring the Java `put`.
    pub resource_bundle_sources: HashMap<String, String>,
    /// Mutation counter for the incremental cache's per-compile
    /// symbols-hash memo (slice 12): bumped by every mutating
    /// method below when the table actually changes. Direct field
    /// writes bypass it; the memo key also carries the three map
    /// lengths, so length-changing direct writes still invalidate.
    pub(crate) version: u64,
    /// Lazily built any-package suffix index for the member-table
    /// `owner_def` fallback (FLEX-266): trailing component
    /// (`a.b.C` / `a.b:C` → `C`) → sorted `(definition, location)`
    /// pairs. Keyed by `(version, definitions.len())` like the
    /// slice-12 memo, so length-changing direct writes invalidate;
    /// a same-length direct rewrite of a location under an existing
    /// key keeps the indexed location (the memo contract).
    pub(crate) suffix_index: std::sync::RwLock<SuffixIndexSlot>,
}

/// Trailing-component → sorted `(definition, location)` pairs
/// (see [`SymbolTable::suffix_index`]).
pub(crate) type SuffixIndexMap = std::collections::HashMap<String, Vec<(String, String)>>;

/// `(version, definitions.len(), index)` memo slot.
pub(crate) type SuffixIndexSlot = Option<(u64, usize, std::sync::Arc<SuffixIndexMap>)>;

impl SymbolTable {
    /// Register a top-level definition; `false` on duplicate (redefinition).
    pub fn define(&mut self, qname: &str, source: &str) -> bool {
        use std::collections::hash_map::Entry;
        // Slice 13: the driver re-registers every committed
        // unit's definitions at each resolveInheritance call;
        // the lookup guard keeps the common duplicate path
        // allocation-free (entry() would clone the key first).
        // Semantics unchanged: first registration wins.
        if self.definitions.contains_key(qname) {
            return false;
        }
        match self.definitions.entry(qname.to_string()) {
            Entry::Vacant(e) => {
                e.insert(source.to_string());
                self.version += 1;
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    pub fn lookup(&self, qname: &str) -> Option<&str> {
        self.definitions.get(qname).map(String::as_str)
    }

    /// Suffix index over `definitions` (see the `suffix_index`
    /// field): rebuilt only when `(version, len)` moved. A poisoned
    /// lock degrades to a fresh uncached build rather than panicking
    /// in a resolve sweep.
    pub(crate) fn defs_by_local(&self) -> std::sync::Arc<SuffixIndexMap> {
        use std::sync::Arc;
        let key = (self.version, self.definitions.len());
        if let Ok(g) = self.suffix_index.read()
            && let Some((v, l, idx)) = g.as_ref()
            && (*v, *l) == key
        {
            return Arc::clone(idx);
        }
        let mut map: SuffixIndexMap = std::collections::HashMap::new();
        for (def, loc) in &self.definitions {
            let local = def.rsplit(['.', ':']).next().unwrap_or(def.as_str());
            map.entry(local.to_string())
                .or_default()
                .push((def.clone(), loc.clone()));
        }
        for pairs in map.values_mut() {
            pairs.sort_unstable();
        }
        let idx = Arc::new(map);
        if let Ok(mut g) = self.suffix_index.write() {
            *g = Some((key.0, key.1, Arc::clone(&idx)));
        }
        idx
    }

    /// `SymbolTable.perCompileData.reuse()` — drop per-pass ASC caches.
    pub fn reuse(&mut self) {}

    /// `SymbolTable.registerMultiName`
    /// (`SymbolTable.java:424-427`): cache a promotion for later phases.
    pub fn register_multi_name(&mut self, multi_name: &MultiName, qname: &str) {
        let previous = self
            .multi_names
            .insert(multi_name.clone(), qname.to_string());
        if previous.as_deref() != Some(qname) {
            self.version += 1;
        }
    }

    /// `SymbolTable.isMultiNameResolved`
    /// (`SymbolTable.java:438-441`): the cached QName for a MultiName, if
    /// an earlier resolve phase promoted it.
    #[must_use]
    pub fn is_multi_name_resolved(&self, multi_name: &MultiName) -> Option<String> {
        self.multi_names.get(multi_name).cloned()
    }

    /// `SymbolTable.registerQName` (`SymbolTable.java:373-384`): record
    /// the defining source, keeping the first registration on conflict.
    /// Returns `false` when the QName was already registered.
    pub fn register_qname(&mut self, qname: &str, source: &str) -> bool {
        self.define(qname, source)
    }

    /// `SymbolTable.findSourceByQName(String, String)`
    /// (`SymbolTable.java:411-414`): the source defining
    /// `(namespaceURI, localPart)`. The port stores QNames in dotted and
    /// colon folds (SWC seeds register both, `resolve/sources.rs:176-177`;
    /// unit definitions are dotted), so both folds answer here.
    /// `SymbolTable.registerResourceBundle`
    /// (`SymbolTable.java:386-395`): record the source providing a
    /// resource bundle under its bundle name, overwriting any earlier
    /// registration.
    pub fn register_resource_bundle(&mut self, rb_name: &str, source: &str) {
        let previous = self
            .resource_bundle_sources
            .insert(rb_name.to_string(), source.to_string());
        if previous.as_deref() != Some(source) {
            self.version += 1;
        }
    }

    /// `SymbolTable.findSourceByResourceBundleName`
    /// (`SymbolTable.java:416-419`): the source registered for a
    /// resource-bundle name, if any.
    #[must_use]
    pub fn find_source_by_resource_bundle_name(&self, rb_name: &str) -> Option<&str> {
        self.resource_bundle_sources
            .get(rb_name)
            .map(String::as_str)
    }

    #[must_use]
    pub fn find_source_by_qname(&self, namespace: &str, local: &str) -> Option<String> {
        if namespace.is_empty() {
            return self.lookup(local).map(ToString::to_string);
        }
        self.lookup(&format!("{namespace}.{local}"))
            .or_else(|| self.lookup(&format!("{namespace}:{local}")))
            .map(ToString::to_string)
    }
}

/// MultiName → QName promotion cache (`SymbolTable.multiNames`,
/// `SymbolTable.java:269`). Kept as a field type alias target so
/// `unit.rs` stays the single definition site for the table shape.
pub type MultiNameCache = HashMap<MultiName, String>;
