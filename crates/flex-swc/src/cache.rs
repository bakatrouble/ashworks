//! `SwcCache` spike — load + memoize SWCs by path/mtime.
//!
//! Mirrors the two-level idea from `flex2.compiler.swc.SwcCache`
//! (per-SWC LRU + directory scan) with a deliberately small scope:
//! single-threaded, whole-`catalog.xml` parse on load, mtime check for
//! staleness. Eviction policy and RSL handling stay future work.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::archive::{ArchiveError, SwcArchive};
use crate::types::SwcCatalog;

/// One loaded SWC: archive bytes + parsed catalog + source mtime.
#[derive(Debug)]
pub struct CachedSwc {
    pub location: String,
    pub modified: Option<i64>,
    pub archive: SwcArchive,
    pub catalog: SwcCatalog,
}

impl CachedSwc {
    #[must_use]
    pub fn script_count(&self) -> usize {
        self.catalog.script_count()
    }
    #[must_use]
    pub fn def_count(&self) -> usize {
        self.catalog.def_count()
    }
}

/// Cache failure.
#[derive(Debug)]
pub enum CacheError {
    NotFound(String),
    Archive(ArchiveError),
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CacheError::NotFound(p) => write!(f, "swc not found: {p}"),
            CacheError::Archive(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CacheError::Archive(e) => Some(e),
            CacheError::NotFound(_) => None,
        }
    }
}

impl From<ArchiveError> for CacheError {
    fn from(e: ArchiveError) -> Self {
        CacheError::Archive(e)
    }
}

/// Minimal `SwcCache`.
///
/// Mirrors the two-level idea from `flex2.compiler.swc.SwcCache`
/// (per-SWC `SwcLRUCache` + directory scan) with a deliberately small
/// scope: single-threaded, whole-`catalog.xml` parse on load, mtime check
/// for staleness.
///
/// Differences from Java, by choice: eviction is FIFO on insertion order
/// (approximating `SwcLRUCache`'s `CACHE_INITIAL_SIZE`/`CACHE_MAX_SIZE`
/// without usage tracking), and `lazy_read` is accepted for API parity but
/// reads stay eager in memory (the largest real `library.swf` is ~2 MB).
#[derive(Debug)]
pub struct SwcCache {
    entries: HashMap<String, CachedSwc>,
    insertion_order: Vec<String>,
    /// When false, always re-read from disk (mirrors `useCache=false` tests).
    pub use_cache: bool,
    /// Accepted for `SwcCache.setLazyRead` parity; reads stay eager.
    pub lazy_read: bool,
    /// Maximum entries before the oldest-inserted entry is evicted.
    /// Defaults to `CACHE_MAX_SIZE` (66). `None` disables eviction.
    pub max_entries: Option<usize>,
    evicted: usize,
}

impl Default for SwcCache {
    fn default() -> Self {
        SwcCache::new()
    }
}

impl SwcCache {
    #[must_use]
    pub fn new() -> Self {
        SwcCache {
            entries: HashMap::new(),
            insertion_order: Vec::new(),
            use_cache: true,
            lazy_read: true,
            max_entries: Some(66),
            evicted: 0,
        }
    }

    /// Mirror of `SwcCache.setLazyRead` (accepted; reads stay eager).
    pub fn set_lazy_read(&mut self, lazy: bool) {
        self.lazy_read = lazy;
    }

    /// Number of evictions performed so far (diagnostic).
    #[must_use]
    pub fn evictions(&self) -> usize {
        self.evicted
    }

    fn insert(&mut self, location: String, entry: CachedSwc) {
        if !self.entries.contains_key(&location) {
            self.insertion_order.push(location.clone());
        }
        self.entries.insert(location, entry);
        if let Some(max) = self.max_entries {
            while self.entries.len() > max {
                let oldest = self.insertion_order.remove(0);
                if self.entries.remove(&oldest).is_some() {
                    self.evicted += 1;
                }
            }
        }
    }

    /// Drop one entry (mirror of `SwcCache.remove`).
    pub fn remove(&mut self, location: &str) -> bool {
        if self.entries.remove(location).is_some() {
            self.insertion_order.retain(|l| l != location);
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn contains(&self, location: &str) -> bool {
        self.entries.contains_key(location)
    }

    #[must_use]
    pub fn get(&self, location: &str) -> Option<&CachedSwc> {
        self.entries.get(location)
    }

    /// Load one `.swc` file (or exploded directory holding `catalog.xml`).
    pub fn load(&mut self, path: &Path) -> Result<String, CacheError> {
        let location = path.to_string_lossy().into_owned();
        let mtime = file_mtime(path);

        let fresh = self.use_cache
            && match self.entries.get(&location) {
                Some(hit) => hit.modified == mtime,
                None => false,
            };
        if fresh {
            return Ok(location);
        }

        let (archive, catalog) = read_catalog_at(path)?;
        let entry = CachedSwc {
            location: location.clone(),
            modified: mtime,
            archive,
            catalog,
        };
        self.insert(location.clone(), entry);
        Ok(location)
    }

    /// Scan one path: a single `.swc` file, or a directory (one level,
    /// `*.swc`, skipping `*-generated.swc` like `SwcCache.getSwcs`).
    pub fn load_path(&mut self, path: &Path) -> Result<Vec<String>, CacheError> {
        if !path.exists() {
            return Err(CacheError::NotFound(path.to_string_lossy().into_owned()));
        }
        if path.is_file() {
            let loc = self.load(path)?;
            return Ok(vec![loc]);
        }
        let mut names = sorted_swc_files(path)?;
        let mut loaded = Vec::new();
        for p in names.drain(..) {
            let loc = p.to_string_lossy().into_owned();
            self.load(&p)?;
            loaded.push(loc);
        }
        Ok(loaded)
    }

    /// Recursively scan a directory tree for `.swc` files (same
    /// `*.swc` / skip-`*-generated.swc` filter as [`SwcCache::load_path`]).
    ///
    /// The real SDK `frameworks/` tree nests SWCs up to three levels deep
    /// (`libs/air/`, `libs/player/<ver>/`, `locale/<xx>/`), which a
    /// one-level scan misses — this is the entry point for whole-tree
    /// verification (`SwcCache.getSwcs` callers pass several dirs instead).
    pub fn load_recursive(&mut self, root: &Path) -> Result<Vec<String>, CacheError> {
        if !root.exists() {
            return Err(CacheError::NotFound(root.to_string_lossy().into_owned()));
        }
        if root.is_file() {
            let loc = self.load(root)?;
            return Ok(vec![loc]);
        }
        let mut names = Vec::new();
        collect_swc_files(root, &mut names)?;
        names.sort();
        let mut loaded = Vec::new();
        for p in names {
            let loc = p.to_string_lossy().into_owned();
            self.load(&p)?;
            loaded.push(loc);
        }
        Ok(loaded)
    }
}

fn is_cacheable_swc(p: &Path) -> bool {
    p.is_file()
        && p.extension().is_some_and(|x| x == "swc")
        && !p
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with("-generated.swc"))
}

fn sorted_swc_files(dir: &Path) -> Result<Vec<PathBuf>, CacheError> {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| CacheError::Archive(ArchiveError::Io(e)))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| is_cacheable_swc(p))
        .collect();
    names.sort();
    Ok(names)
}

fn collect_swc_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CacheError> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| CacheError::Archive(ArchiveError::Io(e)))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_swc_files(&p, out)?;
        } else if is_cacheable_swc(&p) {
            out.push(p);
        }
    }
    Ok(())
}

fn file_mtime(path: &Path) -> Option<i64> {
    // `u64` seconds → `i64`: saturate on absurd far-future mtimes instead
    // of wrapping; only equality with a later read matters here.
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
}

fn read_catalog_at(path: &Path) -> Result<(SwcArchive, SwcCatalog), CacheError> {
    if path.is_dir() {
        let catalog_path = path.join(crate::archive::CATALOG_XML);
        let text = std::fs::read_to_string(&catalog_path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CacheError::NotFound(catalog_path.to_string_lossy().into_owned())
            } else {
                CacheError::Archive(ArchiveError::Io(e))
            }
        })?;
        let catalog = crate::catalog::parse_catalog_xml(&text)
            .map_err(crate::archive::ArchiveError::Catalog)?;
        // Exploded SWCs (`SwcDirectoryArchive`) keep payloads as loose
        // files; preload each catalog library payload so the link-side
        // `library.swf` index reads from memory like zipped archives.
        let mut entries =
            HashMap::from([(crate::archive::CATALOG_XML.to_string(), text.into_bytes())]);
        for library_path in catalog.libraries.keys() {
            let payload = path.join(library_path);
            if payload.is_file() {
                if let Ok(bytes) = std::fs::read(&payload) {
                    entries.insert(library_path.clone(), bytes);
                }
            }
        }
        let archive = SwcArchive {
            location: path.to_string_lossy().into_owned(),
            entries,
        };
        return Ok((archive, catalog));
    }
    let archive = SwcArchive::open(path)?;
    let catalog = archive.parse_catalog()?;
    Ok((archive, catalog))
}
