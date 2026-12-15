//! `SwcCache` spike — load + memoize SWCs by path/mtime.
//!
//! Mirrors the two-level idea from `flex2.compiler.swc.SwcCache`
//! (per-SWC LRU + directory scan) with a deliberately small scope:
//! whole-`catalog.xml` parse on load, mtime check for staleness.
//! Eviction policy and RSL handling stay future work.
//!
//! Directory loads (`load_path`/`load_recursive`) honor the `jobs`
//! knob (slice 1, FLEX-1): with `jobs > 1` per-file reads run on a
//! rayon pool, but cache insertion — eviction order, returned
//! location order, first-error reporting — stays in input order, so
//! every `jobs` value yields identical state/diagnostics. See
//! `docs/workflow/parallelize.md`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::archive::{ArchiveError, SwcArchive};
use crate::types::SwcCatalog;

/// One loaded SWC: archive bytes + parsed catalog + source mtime.
#[derive(Debug, Clone)]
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
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("swc not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Archive(#[from] ArchiveError),
}

/// Minimal `SwcCache`.
///
/// Mirrors the two-level idea from `flex2.compiler.swc.SwcCache`
/// (per-SWC `SwcLRUCache` + directory scan) with a deliberately small
/// scope: whole-`catalog.xml` parse on load, mtime check
/// for staleness. `Clone` is a deep copy (archive bytes included) so
/// multi-target invocations can share one parse across targets.
/// Directory loads honor `set_jobs` (see [`SwcCache::load_path`]);
/// the cache itself stays single-writer — parallel workers only run
/// the pure per-file read, never touch the map.
///
/// Differences from Java, by choice: eviction is FIFO on insertion order
/// (approximating `SwcLRUCache`'s `CACHE_INITIAL_SIZE`/`CACHE_MAX_SIZE`
/// without usage tracking), and `lazy_read` is accepted for API parity but
/// reads stay eager in memory (the largest real `library.swf` is ~2 MB).
#[derive(Debug, Clone)]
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
    /// Worker count for directory loads; `1` (the default) is the
    /// exact serial baseline. Set via [`SwcCache::set_jobs`].
    jobs: usize,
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
            jobs: 1,
        }
    }

    /// Set the worker count for directory loads; `0` normalizes to
    /// `1` (serial baseline). Ordering never depends on this value:
    /// reads may finish in any order, insertion is in input order.
    pub fn set_jobs(&mut self, jobs: usize) {
        self.jobs = jobs.max(1);
    }

    /// Current worker count for directory loads (always `>= 1`).
    #[must_use]
    pub fn jobs(&self) -> usize {
        self.jobs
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
        let names = sorted_swc_files(path)?;
        self.load_files(&names)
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
        self.load_files(&names)
    }

    /// Load every path, returning locations in input order.
    ///
    /// `jobs = 1` is the historical serial loop: the first error in
    /// input order stops the load with earlier entries inserted.
    /// `jobs > 1` parallelizes only the pure read step
    /// ([`read_catalog_at`]: archive open + catalog parse, no shared
    /// state) on a rayon pool capped at the miss count, then inserts
    /// sequentially in input order — stopping at the same first
    /// error with the same prior insertions — so cache state,
    /// eviction counts, returned order and the reported error are
    /// identical for every `jobs` value.
    fn load_files(&mut self, paths: &[PathBuf]) -> Result<Vec<String>, CacheError> {
        if self.jobs <= 1 || paths.len() <= 1 {
            let mut loaded = Vec::with_capacity(paths.len());
            for p in paths {
                loaded.push(self.load(p)?);
            }
            return Ok(loaded);
        }
        // Slot `i` is `None` for a fresh cache hit, else the read
        // result for `paths[i]`; misses fill in pool order of
        // completion but land in their input slots.
        let locations: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let modified: Vec<Option<i64>> = paths.iter().map(|p| file_mtime(p)).collect();
        let miss: Vec<usize> = (0..paths.len())
            .filter(|&i| {
                !(self.use_cache
                    && matches!(self.entries.get(&locations[i]), Some(hit) if hit.modified == modified[i]))
            })
            .collect();
        let mut slots: Vec<Option<Result<(SwcArchive, SwcCatalog), CacheError>>> = Vec::new();
        slots.resize_with(paths.len(), || None);
        let read_results = read_misses(paths, &miss, self.jobs);
        for (slot, result) in miss.iter().zip(read_results) {
            slots[*slot] = Some(result);
        }
        let mut loaded = Vec::with_capacity(paths.len());
        for (i, slot) in slots.into_iter().enumerate() {
            match slot {
                None => loaded.push(locations[i].clone()),
                Some(Err(err)) => return Err(err),
                Some(Ok((archive, catalog))) => {
                    self.insert(
                        locations[i].clone(),
                        CachedSwc {
                            location: locations[i].clone(),
                            modified: modified[i],
                            archive,
                            catalog,
                        },
                    );
                    loaded.push(locations[i].clone());
                }
            }
        }
        Ok(loaded)
    }
}

/// Read the miss paths concurrently; results stay in `miss` order
/// (rayon's indexed `par_iter` collect is order-preserving). A pool
/// that fails to build falls back to the serial reads.
fn read_misses(
    paths: &[PathBuf],
    miss: &[usize],
    jobs: usize,
) -> Vec<Result<(SwcArchive, SwcCatalog), CacheError>> {
    use rayon::prelude::*;
    let threads = jobs.min(miss.len()).max(1);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build();
    match pool {
        Ok(pool) => pool.install(|| {
            miss.par_iter()
                .map(|&i| read_catalog_at(&paths[i]))
                .collect()
        }),
        Err(_) => miss.iter().map(|&i| read_catalog_at(&paths[i])).collect(),
    }
}

/// Directory-scan filter: Java `SwcCache.getSwcs`
/// (`SwcCache.java:66,219-220`) skips `*-generated.swc` by filename
/// suffix (`GENSWC_EXTENSION`) — the name IS the reference
/// mechanism here (no creation-site kind exists for on-disk SWCs),
/// so this stays name-based by design.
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
            if payload.is_file()
                && let Ok(bytes) = std::fs::read(&payload)
            {
                entries.insert(library_path.clone(), bytes);
            }
        }
        let archive = SwcArchive {
            location: path.to_string_lossy().into_owned(),
            entries,
            entry_order: Vec::new(),
            dos_times: HashMap::new(),
        };
        return Ok((archive, catalog));
    }
    let archive = SwcArchive::open(path)?;
    let catalog = archive.parse_catalog()?;
    Ok((archive, catalog))
}
