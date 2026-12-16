//! `SwcCache` spike — load + memoize SWCs by path/mtime. Mirrors the two-level idea from
//! `flex2.compiler.swc.SwcCache` (per-SWC LRU + directory scan) at small scope: whole-
//! `catalog.xml` parse on load, mtime staleness check; eviction/RSL handling stay future work.
//! Directory/bulk loads honor `jobs` (FLEX-1 slices 1/3a): reads may run on a rayon pool, but
//! insertion — eviction, returned order, first-error reporting — stays in input order.

use std::collections::{HashMap, HashSet};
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

/// Minimal `SwcCache` (see module doc). `Clone` is a deep copy so multi-target invocations
/// can share one parse across targets. Loads honor `set_jobs`; the cache stays single-writer
/// — parallel workers only run the pure per-file read, never touch the map. Differences from
/// Java, by choice: eviction is FIFO on insertion order (not usage-tracked LRU), and
/// `lazy_read` is accepted for API parity but reads stay eager (largest real `library.swf` ~2 MB).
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

    /// Set the worker count for directory/bulk loads (`0` = serial).
    /// Ordering never depends on this value: insertion is input-ordered.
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
        let mut reads = self.read_units(std::slice::from_ref(&path.to_path_buf()));
        match reads.pop() {
            Some(Ok(Some(entry))) => {
                self.insert(location.clone(), entry);
                Ok(location)
            }
            Some(Ok(None)) => Ok(location),
            Some(Err(err)) => Err(err),
            None => Err(CacheError::NotFound(location)),
        }
    }

    /// Scan one path: a single `.swc` file, or a directory (one level, `*.swc`,
    /// skipping `*-generated.swc` like `SwcCache.getSwcs`).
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

    /// Recursively scan a tree for `.swc` files (same filter as [`load_path`](Self::load_path));
    /// the SDK `frameworks/` tree nests SWCs three levels deep, which a one-level scan misses.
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

    /// Load every path as one archive, returning locations in input order. The first error
    /// in input order stops the load with earlier entries inserted (see
    /// [`load_many`](Self::load_many) for the continue-on-error bulk form); identical for
    /// every `jobs` value because insertion is sequential in input order.
    fn load_files(&mut self, paths: &[PathBuf]) -> Result<Vec<String>, CacheError> {
        let mut loaded = Vec::with_capacity(paths.len());
        for (path, read) in paths.iter().zip(self.read_units(paths)) {
            match read? {
                None => loaded.push(path.to_string_lossy().into_owned()),
                Some(entry) => {
                    let location = entry.location.clone();
                    self.insert(location.clone(), entry);
                    loaded.push(location);
                }
            }
        }
        Ok(loaded)
    }

    /// Load each path as one archive (file or exploded dir), one result per path in input
    /// order, continuing past failures (the locale-dir bulk loader, slice 3a — unlike
    /// [`load_path`](Self::load_path)'s first-error stop). Hits are `Ok` without
    /// reinsertion; inserts stay in input order.
    pub fn load_many(&mut self, paths: &[PathBuf]) -> Vec<Result<String, CacheError>> {
        let mut out = Vec::with_capacity(paths.len());
        for (path, read) in paths.iter().zip(self.read_units(paths)) {
            match read {
                Err(err) => out.push(Err(err)),
                Ok(None) => out.push(Ok(path.to_string_lossy().into_owned())),
                Ok(Some(entry)) => {
                    let location = entry.location.clone();
                    self.insert(location.clone(), entry);
                    out.push(Ok(location));
                }
            }
        }
        out
    }

    /// Resolve each unit without inserting: `Ok(None)` = fresh cache hit, `Ok(Some(entry))`
    /// = miss read, `Err` = read failure. `jobs > 1` reads misses on a rayon pool (results
    /// land in input slots); reads are pure (`read_catalog_at`), so upfront hit/mtime
    /// snapshots change no observable state vs serial.
    fn read_units(&self, paths: &[PathBuf]) -> Vec<Result<Option<CachedSwc>, CacheError>> {
        let locations: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let modified: Vec<Option<i64>> = paths.iter().map(|p| file_mtime(p)).collect();
        let entry = |i: usize, archive: SwcArchive, catalog: SwcCatalog| CachedSwc {
            location: locations[i].clone(),
            modified: modified[i],
            archive,
            catalog,
        };
        if self.jobs <= 1 || paths.len() <= 1 {
            return (0..paths.len())
                .map(|i| {
                    let fresh = self.use_cache
                        && matches!(self.entries.get(&locations[i]), Some(hit) if hit.modified == modified[i]);
                    if fresh {
                        Ok(None)
                    } else {
                        read_catalog_at(&paths[i]).map(|(a, c)| Some(entry(i, a, c)))
                    }
                })
                .collect();
        }
        let miss: Vec<usize> = (0..paths.len())
            .filter(|&i| {
                !(self.use_cache
                    && matches!(self.entries.get(&locations[i]), Some(hit) if hit.modified == modified[i]))
            })
            .collect();
        let mut slots: Vec<Option<Result<(SwcArchive, SwcCatalog), CacheError>>> = Vec::new();
        slots.resize_with(paths.len(), || None);
        for (slot, result) in miss.iter().zip(read_misses(paths, &miss, self.jobs)) {
            slots[*slot] = Some(result);
        }
        slots
            .into_iter()
            .enumerate()
            .map(|(i, slot)| match slot {
                None => Ok(None),
                Some(Ok((archive, catalog))) => Ok(Some(entry(i, archive, catalog))),
                Some(Err(err)) => Err(err),
            })
            .collect()
    }
}

/// Read misses concurrently (order-preserving; serial fallback).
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

/// Directory-scan filter: Java `SwcCache.getSwcs` skips `*-generated.swc` (name-based).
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

/// Recursive SWC scan. Cycle policy (mirrors the test corpus walks): symlinked directories
/// are followed, but each canonical directory is visited at most once, so a cyclic link in
/// a scanned tree terminates instead of descending forever. The caller sorts `out`, so
/// stack order here is unobservable.
fn collect_swc_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CacheError> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if !seen.insert(dir.canonicalize().unwrap_or_else(|_| dir.clone())) {
            continue;
        }
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| CacheError::Archive(ArchiveError::Io(e)))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
            } else if is_cacheable_swc(&p) {
                out.push(p);
            }
        }
    }
    Ok(())
}

fn file_mtime(path: &Path) -> Option<i64> {
    // `u64`→`i64` seconds: saturate on absurd mtimes; only later equality matters.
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
        // Exploded SWCs: preload library payloads (loose files) so the
        // link-side index reads from memory like zipped archives.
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
