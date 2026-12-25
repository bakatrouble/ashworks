//! Player/framework member tables from SWC `library.swf` ABC traits
//! (projected from the shared `ash_abc_core::catalog::ClassCatalog`).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use ash_asc_semantics::typed::{ClassCatalog, ClassView, SharedTables};

use super::catalog_map::{StoredClass, catalog_into, package_functions_from_catalog};
use super::vector_fold::fold_vector_specializations;
use crate::symbol_table::SymbolTable;

/// Per-compile ABC cache: SWC reader plus one parsed class map per archive.
///
/// Both parsed maps are process-wide shared: adapters
/// construct fresh `AbcCache` instances per binding/model pass, and
/// per-instance caches re-opened every SWC (full ZIP inflate +
/// catalog parse) and re-parsed every `library.swf` (CWS inflate +
/// ABC parse) per pass — ~30% of compile CPU on the hello-world
/// profile. Sharing is output-identical: entries are pure functions
/// of the SWC bytes, keyed by `(location, mtime, len)` (the
/// `SwcCache` freshness contract plus length). The catalog build
/// itself is the flex-swc process-wide memo, so the
/// chains/member harvests share it; the sibling-source map stays
/// per-instance (watch-mode source edits must re-parse; parsed
/// hits short-circuit both).
/// Freshness key for the shared memos: `(mtime secs, len)` from
/// metadata — the `SwcCache` contract plus length, so a same-second
/// rewrite with different content (different size) still misses.
type SwcKey = Option<(i64, u64)>;

/// Process-shared parsed-class memo: location → `(key, classes)`.
type ParsedClasses = HashMap<String, (SwcKey, Arc<HashMap<String, StoredClass>>)>;

type PackageFunctions = HashMap<String, (SwcKey, HashSet<String>)>;

#[derive(Debug)]
pub struct AbcCache {
    parsed: Arc<RwLock<ParsedClasses>>,
    /// Package-level function QNames per SWC (see [`AbcCache::is_package_function`]).
    package_functions: Arc<RwLock<PackageFunctions>>,
    /// Sibling `.as` units parsed once per compile.
    sources: RwLock<HashMap<String, Option<SharedTables>>>,
}

fn swc_key(location: &str) -> SwcKey {
    let meta = std::fs::metadata(location).ok()?;
    let mtime = ash_swc::cache::file_mtime(Path::new(location))?;
    Some((mtime, meta.len()))
}

fn shared_parsed() -> Arc<RwLock<ParsedClasses>> {
    static CACHE: OnceLock<Arc<RwLock<ParsedClasses>>> = OnceLock::new();
    Arc::clone(CACHE.get_or_init(|| Arc::new(RwLock::new(HashMap::new()))))
}

fn shared_package_functions() -> Arc<RwLock<PackageFunctions>> {
    static CACHE: OnceLock<Arc<RwLock<PackageFunctions>>> = OnceLock::new();
    Arc::clone(CACHE.get_or_init(|| Arc::new(RwLock::new(HashMap::new()))))
}

impl Default for AbcCache {
    fn default() -> Self {
        Self {
            parsed: shared_parsed(),
            package_functions: shared_package_functions(),
            sources: RwLock::new(HashMap::new()),
        }
    }
}

impl AbcCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply `read` to the resolved table of the source unit at `location`,
    /// parsing and resolving that file on first use.
    fn with_source<T>(
        &self,
        location: &str,
        canonical: &str,
        read: impl FnOnce(&SharedTables) -> Option<T>,
    ) -> Option<T> {
        if let Ok(sources) = self.sources.read() {
            match sources.get(location) {
                Some(Some(tables)) => return read(tables),
                Some(None) => return None,
                None => {}
            }
        }
        let tables = super::source_tables::parse_source_tables(location, canonical);
        if let Ok(mut sources) = self.sources.write() {
            sources
                .entry(location.to_string())
                .or_insert_with(|| tables.clone());
        }
        match self.sources.read() {
            Ok(sources) => sources
                .get(location)
                .and_then(|stored| stored.as_ref())
                .and_then(read),
            Err(_) => tables.as_ref().and_then(read),
        }
    }

    /// Parsed class map for the SWC at `location` (empty when unreadable).
    /// Shared `Arc`: callers must not clone the whole map per lookup (32).
    /// Process-shared, mtime-validated (see the struct doc).
    pub(crate) fn classes_for(&self, location: &str) -> Arc<HashMap<String, StoredClass>> {
        let key = swc_key(location);
        if let Ok(g) = self.parsed.read()
            && let Some((k, v)) = g.get(location)
            && *k == key
        {
            return Arc::clone(v);
        }
        let value = Arc::new(Self::parse_library(location));
        if let Ok(mut w) = self.parsed.write() {
            match w.get(location) {
                Some((k, v)) if *k == key => return Arc::clone(v),
                _ => {
                    w.insert(location.to_string(), (key, Arc::clone(&value)));
                }
            }
        }
        value
    }

    /// Parsed class map for one archive (empty on any unreadable step).
    /// The catalog comes from the flex-swc process-wide memo:
    /// one build per SWC shared with the harvests,
    /// instead of a private re-decode of every payload. Payload
    /// order is SWF tag order (the index-map order was hash order);
    /// per-QName projection is last-wins either way.
    fn parse_library(location: &str) -> HashMap<String, StoredClass> {
        let mut out = HashMap::new();
        let Ok(catalog) = ash_swc::catalog_from_swc(Path::new(location)) else {
            return out;
        };
        catalog_into(&catalog, &mut out);
        fold_vector_specializations(&mut out);
        out
    }

    /// Package-level function QNames declared by the SWC at `location`.
    /// Process-shared, mtime-validated (see the struct doc).
    pub(crate) fn package_functions_for(&self, location: &str) -> HashSet<String> {
        let key = swc_key(location);
        if let Ok(g) = self.package_functions.read()
            && let Some((k, v)) = g.get(location)
            && *k == key
        {
            return v.clone();
        }
        let mut out = HashSet::new();
        if let Ok(catalog) = ash_swc::catalog_from_swc(Path::new(location)) {
            out = package_functions_from_catalog(&catalog);
        }
        if let Ok(mut w) = self.package_functions.write() {
            w.insert(location.to_string(), (key, out.clone()));
        }
        out
    }

    /// `true` when `qname` resolves via `symbols` to an SWC package-level
    /// function (`flash.utils.getTimer`): Java records no dep for resolved
    /// free-function calls, so the harvest drops those. Own-source (`.as`)
    /// definitions never answer `true` (dropping them could break closure).
    #[must_use]
    pub fn is_package_function(&self, symbols: &SymbolTable, qname: &str) -> bool {
        let dotted = qname.replace(':', ".");
        let Some((location, canonical)) =
            AbcMemberTables::new(symbols.snapshot_arc(), self).owner_def(&dotted)
        else {
            return false;
        };
        let path = Path::new(&location);
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("swc"))
        {
            return false;
        }
        self.package_functions_for(&location).contains(&canonical)
    }
}

/// `ClassCatalog` over SWC ABC traits, located through the driver symbol table.
#[derive(Debug)]
pub struct AbcMemberTables<'a> {
    index: Arc<crate::SymbolIndex>,
    cache: &'a AbcCache,
    source_path: Option<&'a crate::SourcePath>,
}

impl<'a> AbcMemberTables<'a> {
    #[must_use]
    pub fn new(index: Arc<crate::SymbolIndex>, cache: &'a AbcCache) -> Self {
        Self {
            index,
            cache,
            source_path: None,
        }
    }

    /// Attach the compile's source path: definition lookup then
    /// follows Java `findDefinition` precedence (`CompilerAPI.java:
    /// 3230-3268`) — staged source, sourcepath first-hit, SWC.
    #[must_use]
    pub fn with_source_path(mut self, source_path: Option<&'a crate::SourcePath>) -> Self {
        self.source_path = source_path;
        self
    }

    /// Defining SWC location plus the canonical dotted definition for
    /// `qname`: exact folds first, then the first any-package suffix hit
    /// (deterministic: smallest location).
    #[must_use]
    pub fn owner_def(&self, qname: &str) -> Option<(String, String)> {
        self.index.owner_def(&ash_ids::QName::parse_any(qname))
    }

    /// Class view from one defining location: sibling source units
    /// (`.as`/`.mxml`) answer from their own parsed tables, SWC
    /// locations from their catalog traits. `None` when the location
    /// does not provide `canonical` (the `adjustDefinitionName`
    /// mismatch arm).
    fn view_from(&self, location: &str, canonical: &str) -> Option<ClassView> {
        let path = Path::new(location);
        if !path.is_file() {
            return None;
        }
        // Sibling source units (`.as` or `.mxml` document classes)
        // carry their own members/bases/interfaces from their tables.
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase);
        if matches!(extension.as_deref(), Some("as" | "mxml")) {
            return self
                .cache
                .with_source(location, canonical, |tables| tables.class_view(canonical));
        }
        if extension.as_deref() != Some("swc") {
            return None;
        }
        let classes = self.cache.classes_for(location);
        let stored = classes.get(canonical)?;
        Some(ClassView {
            qname: canonical.to_string(),
            base: stored.base.clone(),
            interfaces: stored.interfaces.clone(),
            members: stored
                .members
                .iter()
                .map(|member| member.name.clone())
                .collect(),
            member_details: stored.member_details.clone(),
            is_interface: stored.is_interface,
            is_final: stored.is_final,
            is_dynamic: stored.is_dynamic,
            partial_traits: false,
        })
    }
}

impl ClassCatalog for AbcMemberTables<'_> {
    fn namespace_uri_by_name(&self, name: &str) -> Option<String> {
        let (location, canonical) = self.owner_def(name)?;
        let catalog = ash_swc::catalog_from_swc(Path::new(&location)).ok()?;
        catalog
            .namespace_values()
            .iter()
            .find(|(dotted, _)| *dotted == canonical)
            .map(|(_, uri)| uri.clone())
    }

    fn class_view(&self, qname: &str) -> Option<ClassView> {
        let dotted = qname.replace(':', ".");
        let parsed = ash_ids::QName::parse_any(&dotted);
        let canonical = parsed.dotted().to_string();
        let exact = self.index.lookup(&parsed).map(|source| source.to_string());
        let is_swc = |location: &str| {
            Path::new(location)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"))
        };
        // Java `findDefinition` precedence (`CompilerAPI.java:3230-3268`):
        // staged sources first, then the source path (first directory
        // hit whose file declares the QName — `adjustDefinitionName`,
        // `SourcePathBase.java:423-440`), then the SWC context. A
        // staged SWC registration therefore yields to a sourcepath
        // file, exactly as the reference pulls the source unit in
        // preference to the catalog entry.
        if let Some(location) = &exact
            && !is_swc(location)
            && let Some(view) = self.view_from(location, &canonical)
        {
            return Some(view);
        }
        if let Some(source_path) = self.source_path
            && let Some(source) = source_path.resolve_source(&dotted)
            && let Some(view) = self.view_from(&source.name, &canonical)
        {
            return Some(view);
        }
        if let Some(location) = &exact
            && let Some(view) = self.view_from(location, &canonical)
        {
            return Some(view);
        }
        // Any-package suffix fallback over the registered definitions
        // (exact misses only; the arms above already tried the exact
        // location).
        if exact.is_some() {
            return None;
        }
        let (location, canonical) = self.owner_def(&dotted)?;
        self.view_from(&location, &canonical)
    }

    fn resolve_class(&self, package_hint: Option<&str>, short: &str) -> Option<ClassView> {
        // Hint-qualified first (the chain head may already be qualified),
        // then the bare short name (the any-package scan in `class_view`
        // covers top-level player classes like `Error`).
        if let Some(package) = package_hint.filter(|package| !package.is_empty())
            && let Some(view) = self.class_view(&format!("{package}.{short}"))
        {
            return Some(view);
        }
        self.class_view(short)
    }
}
