//! Player/framework member tables from SWC `library.swf` ABC traits
//! (projected from the shared `abc_core::catalog::ClassCatalog`).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use asc_frontend::typed::{ClassCatalog, ClassView, SharedTables};

use super::catalog_map::{StoredClass, catalog_into, package_functions_from_catalog};
use super::vector_fold::fold_vector_specializations;
use crate::SymbolTable;

/// Parse + resolve one source unit alone and view its classes/interfaces.
fn parse_source_tables(location: &str, canonical: &str) -> Option<SharedTables> {
    // Synthesized `.mxml` views are partial (script/id surface only).
    let partial_traits = location.to_ascii_lowercase().ends_with(".mxml");
    let text = if partial_traits {
        super::mxml_class::mxml_superclass(location, canonical)?.text
    } else {
        std::fs::read_to_string(location).ok()?
    };
    let program = asc_frontend::parser::parse(&text).ok()?;
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.add_source(location, &program);
    let resolution = resolver.finish();
    let mut tables = SharedTables::new();
    for symbols in resolution.packages.values() {
        for info in symbols.classes.values() {
            tables.insert(ClassView {
                qname: info.fqname.clone(),
                base: info.base.clone(),
                interfaces: info.interfaces.clone(),
                members: info.sorted_member_names(),
                member_details: info.member_details.clone(),
                is_interface: false,
                is_final: info.is_final,
                is_dynamic: info.is_dynamic,
                partial_traits,
            });
        }
        for info in symbols.interfaces.values() {
            tables.insert(ClassView {
                qname: info.fqname.clone(),
                base: None,
                interfaces: info.bases.clone(),
                members: info.sorted_member_names(),
                member_details: info.member_details.clone(),
                is_interface: true,
                is_final: info.is_final,
                is_dynamic: info.is_dynamic,
                partial_traits,
            });
        }
    }
    Some(tables)
}

/// Per-compile ABC cache: SWC reader plus one parsed class map per archive.
///
/// Both parsed maps are process-wide shared (FLEX-266): adapters
/// construct fresh `AbcCache` instances per binding/model pass, and
/// per-instance caches re-opened every SWC (full ZIP inflate +
/// catalog parse) and re-parsed every `library.swf` (CWS inflate +
/// ABC parse) per pass — ~30% of compile CPU on the hello-world
/// profile. Sharing is output-identical: entries are pure functions
/// of the SWC bytes, keyed by `(location, mtime, len)` (the
/// `SwcCache` freshness contract plus length). The archive cache
/// and sibling-source map stay per-instance (watch-mode source
/// edits must re-parse; parsed hits short-circuit both).
/// Freshness key for the shared memos: `(mtime secs, len)` from
/// metadata — the `SwcCache` contract plus length, so a same-second
/// rewrite with different content (different size) still misses.
type SwcKey = Option<(i64, u64)>;

/// Process-shared parsed-class memo: location → `(key, classes)`.
type ParsedClasses = HashMap<String, (SwcKey, Arc<HashMap<String, StoredClass>>)>;

type PackageFunctions = HashMap<String, (SwcKey, HashSet<String>)>;

#[derive(Debug)]
pub struct AbcCache {
    swc: Mutex<flex_swc::SwcCache>,
    parsed: Arc<RwLock<ParsedClasses>>,
    /// Package-level function QNames per SWC (see [`AbcCache::is_package_function`]).
    package_functions: Arc<RwLock<PackageFunctions>>,
    /// Sibling `.as` units parsed once per compile.
    sources: RwLock<HashMap<String, Option<SharedTables>>>,
}

fn swc_key(location: &str) -> SwcKey {
    let meta = std::fs::metadata(location).ok()?;
    let mtime = flex_swc::cache::file_mtime(Path::new(location))?;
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
            swc: Mutex::new(flex_swc::SwcCache::new()),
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
        let tables = parse_source_tables(location, canonical);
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
        let value = Arc::new(self.parse_library(location));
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

    /// `library.swf` bytes for the SWC at `location` (`None` for non-SWC
    /// locations and any unreadable step).
    fn library_bytes(&self, location: &str) -> Option<Vec<u8>> {
        let path = Path::new(location);
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("swc"))
        {
            return None;
        }
        // Fresh-hit fast path under the lock; the miss read
        // runs unlocked — pooled installs must never execute
        // while holding this mutex (install helping would run
        // a sibling task on this thread that re-locks).
        let modified = flex_swc::cache::file_mtime(path);
        let hit = {
            let swc = self.swc.lock().ok()?;
            swc.get(location)
                .filter(|c| c.modified == modified)
                .and_then(|c| c.archive.library_bytes(flex_swc::LIBRARY_SWF))
                .map(Vec::from)
        };
        if hit.is_some() {
            return hit;
        }
        let (archive, catalog) = flex_swc::cache::read_catalog_at(path).ok()?;
        let entry = flex_swc::CachedSwc {
            location: location.to_string(),
            modified,
            archive,
            catalog,
        };
        self.swc.lock().ok()?.insert(location.to_string(), entry);
        let swc = self.swc.lock().ok()?;
        swc.get(location)
            .and_then(|c| c.archive.library_bytes(flex_swc::LIBRARY_SWF))
            .map(Vec::from)
    }

    /// Parsed class map for one archive (empty on any unreadable step).
    fn parse_library(&self, location: &str) -> HashMap<String, StoredClass> {
        let mut out = HashMap::new();
        let Some(bytes) = self.library_bytes(location) else {
            return out;
        };
        let Ok(index) = flex_swc::LibrarySwfIndex::parse(&bytes) else {
            return out;
        };
        let payloads: Vec<&[u8]> = index
            .abc_by_script
            .values()
            .chain(index.unnamed_abcs.iter())
            .map(Vec::as_slice)
            .collect();
        let catalog = abc::catalog::ClassCatalog::from_payloads(&payloads);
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
        if let Some(bytes) = self.library_bytes(location)
            && let Ok(index) = flex_swc::LibrarySwfIndex::parse(&bytes)
        {
            let payloads: Vec<&[u8]> = index
                .abc_by_script
                .values()
                .chain(index.unnamed_abcs.iter())
                .map(Vec::as_slice)
                .collect();
            let catalog = abc::catalog::ClassCatalog::from_payloads(&payloads);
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
        let Some((location, canonical)) = AbcMemberTables::new(symbols, self).owner_def(&dotted)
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
    symbols: &'a SymbolTable,
    cache: &'a AbcCache,
}

impl<'a> AbcMemberTables<'a> {
    #[must_use]
    pub fn new(symbols: &'a SymbolTable, cache: &'a AbcCache) -> Self {
        Self { symbols, cache }
    }

    /// Defining SWC location plus the canonical dotted definition for
    /// `qname`: exact folds first, then the first any-package suffix hit
    /// (deterministic: smallest location).
    pub(crate) fn owner_def(&self, qname: &str) -> Option<(String, String)> {
        let dotted = qname.replace(':', ".");
        for fold in [qname.to_string(), dotted.clone(), Self::colon_fold(&dotted)] {
            if let Some(location) = self.symbols.lookup(&fold) {
                // Empty-package definitions (`:String`) canonicalize
                // without the leading dot the ABC class keys omit.
                return Some((
                    location.to_string(),
                    fold.replace(':', ".").trim_start_matches('.').to_string(),
                ));
            }
        }
        // Any-package suffix fallback over the trailing-component
        // index (FLEX-266; was a full `definitions` scan + collect +
        // sort per call): the bucket is pre-sorted, so the first
        // predicate match is the same smallest `(def, location)`
        // the sort used to pick.
        let local = dotted.rsplit('.').next().unwrap_or(dotted.as_str());
        let (dot_suffix, colon_suffix) = (format!(".{dotted}"), format!(":{dotted}"));
        let index = self.symbols.defs_by_local();
        let (def, location) = index.get(local)?.iter().find(|(def, _)| {
            def.as_str() == dotted || def.ends_with(&dot_suffix) || def.ends_with(&colon_suffix)
        })?;
        Some((
            location.clone(),
            def.replace(':', ".").trim_start_matches('.').to_string(),
        ))
    }

    /// `a.b.C` → `a.b:C` when dotted (unchanged otherwise).
    fn colon_fold(dotted: &str) -> String {
        match dotted.rfind('.') {
            Some(i) => {
                let mut colon = dotted.to_string();
                colon.replace_range(i..=i, ":");
                colon
            }
            None => dotted.to_string(),
        }
    }
}

impl ClassCatalog for AbcMemberTables<'_> {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        let dotted = qname.replace(':', ".");
        let (location, canonical) = self.owner_def(&dotted)?;
        let path = Path::new(&location);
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
            return self.cache.with_source(&location, &canonical, |tables| {
                tables.class_view(&canonical)
            });
        }
        if extension.as_deref() != Some("swc") {
            return None;
        }
        let classes = self.cache.classes_for(&location);
        let stored = classes.get(&canonical)?;
        Some(ClassView {
            qname: canonical,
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
