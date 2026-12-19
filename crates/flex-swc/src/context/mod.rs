//! SWC compile-input context — port of `CompilerSwcContext.load` plus the
//! linkage semantics of `-library-path` vs `-external-library-path` vs
//! `-include-libraries` vs `-runtime-shared-library-path`.
//!
//! How `mxmlc` wires the options (`Mxmlc.mxmlc` +
//! `Configuration.getAllExcludedLibraries`):
//!
//! ```text
//! swcContext.load(
//!     compilerConfig.getLibraryPath(),                       // link
//!     Configuration.getAllExcludedLibraries(                 // extern
//!         compilerConfig, configuration),                    //  = external-library-path + RSL SWCs
//!     compilerConfig.getThemeFiles(),
//!     compilerConfig.getIncludeLibraries(),                  // force-link
//!     …)
//! ```
//!
//! Semantics reproduced here ([`Linkage`]):
//!
//! * `Library` (`-library-path`): merged and linked; order ignored, newest
//!   `modtime` wins per def (like `SwcGroup.updateMaps`).
//! * `External` (`-external-library-path`) and `Rsl`
//!   (`-runtime-shared-library-path` SWC): still merged for type checking,
//!   but every def lands in [`SwcContext::externs`] — referenced, never
//!   linked. (The default `flex-config.xml` lists `playerglobal.swc` in
//!   *both* `external-library-path` and `library-path`; the externs set is
//!   what keeps player classes out of the output.)
//! * `Include` (`-include-libraries`): merged, and every def lands in
//!   [`SwcContext::includes`] — linked even when unreferenced.
//!
//! The merged def→script map additionally feeds ASC (`getSource`): each
//! [`DefHit`] carries the script's defs, typed deps (`i`/`n`/`s`/`e`),
//! signature checksum and modtime, and [`SwcContext::abc_for_def`] joins
//! the script name to its ABC bytes via [`crate::library::LibrarySwfIndex`]
//! (the `SwcScript.getABC()` path).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use crate::library::{LibraryIndexError, LibrarySwfIndex};

/// Where a SWC's code goes, per compiler option.
/// Mirrors the four path lists merged by `CompilerSwcContext.load`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Linkage {
    /// `-library-path`: type-check and link.
    Library,
    /// `-external-library-path`: type-check only, never link.
    External,
    /// `-include-libraries`: link even when unreferenced.
    Include,
    /// `-runtime-shared-library-path` SWC: type-check only + RSL URL wiring.
    Rsl,
}

impl Linkage {
    /// `true` for the two type-check-only roles.
    #[must_use]
    pub fn is_extern(self) -> bool {
        matches!(self, Linkage::External | Linkage::Rsl)
    }
}

/// One merged def→script entry: the ASC compile input for a definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefHit {
    /// SWC location (path) owning the winning script.
    pub swc_location: String,
    /// Library path inside the SWC (usually `library.swf`).
    pub library_path: String,
    /// `<script name>` (slash form, e.g. `mx/controls/Button`).
    pub script_name: String,
    /// Script `<mod>` time; the winner is the newest claimant.
    pub modtime: i64,
    /// `<script signatureChecksum?>` (drives incremental rebuilds).
    pub signature_checksum: Option<i64>,
    /// Linkage of the winning assignment.
    pub linkage: Linkage,
    /// All defs of the winning script.
    pub defs: Vec<String>,
    /// `(id, type)` deps of the winning script (`i`/`n`/`s`/`e`).
    pub deps: Vec<(String, Option<String>)>,
}

/// A file from some SWC's `<files>` section (newest mtime wins).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    /// SWC location holding the newest copy.
    pub swc_location: String,
    /// Path inside the SWC.
    pub file_path: String,
    /// `<file mod>` time of the winning copy.
    pub modtime: i64,
}

/// `(namespace-uri, tag-name)` → class name conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingConflict {
    pub uri: String,
    pub name: String,
    pub first_class: String,
    pub second_class: String,
    pub second_swc: String,
}

/// Compile-input context over a set of loaded SWCs.
#[derive(Debug, Default, Clone)]
pub struct SwcContext {
    merged: HashMap<String, DefHit>,
    externs: HashSet<String>,
    includes: HashSet<String>,
    name_mappings: HashMap<(String, String), String>,
    mapping_conflicts: Vec<MappingConflict>,
    packages: HashSet<String>,
    files: HashMap<String, FileRef>,
    /// `(rb namespace, rb local)` → `locale` → `(swc location, file path)`.
    rb_index: HashMap<(String, String), HashMap<String, (String, String)>>,
    loaded: usize,
    /// Memoized `library.swf` parses. `Arc<RwLock<…>>` (not
    /// `RefCell`) so the context stays `Send + Sync` for the
    /// parallel-pipeline slices (FLEX-1): reads dominate, the parse
    /// runs outside the lock, and clones share the memo (values are
    /// immutable once parsed).
    index_cache: Arc<RwLock<HashMap<(String, String), LibrarySwfIndex>>>,
}

mod assemble;

impl SwcContext {
    /// Number of SWC assignments that resolved in the cache.
    #[must_use]
    pub fn loaded(&self) -> usize {
        self.loaded
    }

    /// Number of merged definitions.
    #[must_use]
    pub fn def_count(&self) -> usize {
        self.merged.len()
    }

    /// All defs compiled only for type checking (external + RSL).
    /// Mirrors `CompilerSwcContext.getExterns`.
    #[must_use]
    pub fn externs(&self) -> &HashSet<String> {
        &self.externs
    }

    /// All defs force-linked (`-include-libraries`).
    /// Mirrors `CompilerSwcContext.getIncludes`.
    #[must_use]
    pub fn includes(&self) -> &HashSet<String> {
        &self.includes
    }

    /// `(namespace-uri, tag-name)` → class name mappings.
    #[must_use]
    pub fn name_mappings(&self) -> &HashMap<(String, String), String> {
        &self.name_mappings
    }

    /// Duplicate `(uri, name)` claims (Java throws here; recorded instead).
    #[must_use]
    pub fn mapping_conflicts(&self) -> &[MappingConflict] {
        &self.mapping_conflicts
    }

    /// Packages present in the merged defs (`hasPackage`).
    #[must_use]
    pub fn packages(&self) -> &HashSet<String> {
        &self.packages
    }

    /// Merged `<files>` entries (newest mtime wins).
    #[must_use]
    pub fn files(&self) -> &HashMap<String, FileRef> {
        &self.files
    }

    /// `true` when `hasDefinition` holds for `id`.
    #[must_use]
    pub fn has_definition(&self, id: &str) -> bool {
        self.lookup_def(id).is_some()
    }

    /// `true` when `hasPackage` holds for `package`.
    #[must_use]
    pub fn has_package(&self, package: &str) -> bool {
        self.packages.contains(package)
    }

    /// Look up a definition (`:`- and `.`-tolerant).
    /// Mirrors `CompilerSwcContext.getSource` before `Source` creation.
    #[must_use]
    pub fn lookup_def(&self, id: &str) -> Option<&DefHit> {
        let key = flex_ids::QName::parse_any(id).dotted().to_string();
        self.merged.get(&key)
    }

    /// Linkage of the winning script for `id`, if any.
    #[must_use]
    pub fn linkage_of(&self, id: &str) -> Option<Linkage> {
        self.lookup_def(id).map(|h| h.linkage)
    }

    /// `true` when the winning def is extern (type-check only).
    #[must_use]
    pub fn is_extern(&self, id: &str) -> bool {
        self.lookup_def(id).is_some_and(|h| h.linkage.is_extern())
    }

    /// Signature checksum of a definition (`getChecksum`).
    #[must_use]
    pub fn checksum_of(&self, id: &str) -> Option<i64> {
        self.lookup_def(id)?.signature_checksum
    }

    /// Resource-bundle file for `(namespace, local)` + locale
    /// (`getVirtualFiles`, extension form).
    #[must_use]
    pub fn resource_bundle(
        &self,
        namespace: &str,
        local: &str,
        locale: &str,
    ) -> Option<&(String, String)> {
        self.rb_index
            .get(&(namespace.to_string(), local.to_string()))?
            .get(locale)
    }

    /// Parse (and memoize) the `library.swf` index for one SWC+library.
    fn library_index(
        &self,
        cache: &crate::cache::SwcCache,
        swc_location: &str,
        library_path: &str,
    ) -> Result<LibrarySwfIndex, ContextError> {
        let key = (swc_location.to_string(), library_path.to_string());
        if let Ok(cache) = self.index_cache.read()
            && let Some(index) = cache.get(&key)
        {
            return Ok(index.clone());
        }
        let swc = cache
            .get(swc_location)
            .ok_or_else(|| ContextError::NotCached(swc_location.to_string()))?;
        let bytes = swc.archive.library_bytes(library_path).ok_or_else(|| {
            ContextError::NoLibraryBytes {
                swc: swc_location.to_string(),
                library: library_path.to_string(),
            }
        })?;
        let index = LibrarySwfIndex::parse(bytes).map_err(ContextError::Index)?;
        // Best-effort memo insert: a poisoned lock only loses the
        // cache, never the result (later calls simply re-parse).
        if let Ok(mut cache) = self.index_cache.write() {
            cache.insert(key, index.clone());
        }
        Ok(index)
    }

    /// ABC bytecode for a definition: merged lookup → winning script →
    /// `DoABC2` join. This is the `SwcScript.getABC()` path ASC compiles
    /// against (`CompilerSwcContext.createSource` wraps these bytes in an
    /// `InMemoryFile` with `MimeMappings.ABC`).
    pub fn abc_for_def(
        &self,
        cache: &crate::cache::SwcCache,
        id: &str,
    ) -> Result<Vec<u8>, ContextError> {
        let hit = self
            .lookup_def(id)
            .ok_or_else(|| ContextError::UnknownDef(id.to_string()))?;
        let index = self.library_index(cache, &hit.swc_location, &hit.library_path)?;
        index
            .abc_for_script(&hit.script_name)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| ContextError::NoAbcForScript {
                def: id.to_string(),
                script: hit.script_name.clone(),
            })
    }

    /// SymbolClass closure (colon-form) of the winning script's library.
    ///
    /// Approximation of `SwcScript.getSymbolClasses`: the exact Java walk
    /// follows `DefineTag.getReferences()` transitively, which needs decoded
    /// Define tags (linker business). The library-wide SymbolClass set is a
    /// documented superset of the exact reference set.
    pub fn symbol_closure_for_def(
        &self,
        cache: &crate::cache::SwcCache,
        id: &str,
    ) -> Result<Vec<String>, ContextError> {
        let hit = self
            .lookup_def(id)
            .ok_or_else(|| ContextError::UnknownDef(id.to_string()))?;
        let index = self.library_index(cache, &hit.swc_location, &hit.library_path)?;
        Ok(index.symbol_def_names())
    }
}

/// Compile-input resolution failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContextError {
    #[error("unknown definition: {0}")]
    UnknownDef(String),
    #[error("swc not in cache: {0}")]
    NotCached(String),
    #[error("swc {swc} has no {library} entry")]
    NoLibraryBytes { swc: String, library: String },
    #[error("{0}")]
    Index(LibraryIndexError),
    #[error("no ABC for script {script} (def {def})")]
    NoAbcForScript { def: String, script: String },
}
