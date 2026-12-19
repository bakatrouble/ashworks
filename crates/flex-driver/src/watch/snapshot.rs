//! Snapshot construction for the watch engine: walk the spec's
//! directories collecting file paths, then hash each file's
//! contents (FNV-1a, streaming). Splitting collect from hash
//! lets large trees hash in parallel (slice 6) while the walk
//! stays a plain sequential traversal; the resulting map is
//! identical either way (BTreeMap keyed by path).

use std::collections::{BTreeMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{WatchSpec, absolutize_lexical};

/// Content snapshot: path -> (byte length, FNV-1a content hash).
pub(super) type Snapshot = BTreeMap<PathBuf, (u64, u64)>;

/// Below this many files, hashing stays serial (pool dispatch
/// and collection overhead would dominate small trees).
const PAR_THRESHOLD: usize = 256;

/// One hash pass: every regular file under `spec.dirs` (recursive,
/// `.git` skipped, symlink cycles cut by canonicalized visited
/// dirs) plus every `spec.files` entry, minus exclusions.
/// Unreadable/vanishing files record as absent, which the
/// debounce pass absorbs.
pub(super) fn snapshot(
    spec: &WatchSpec,
    excl_files: &HashSet<PathBuf>,
    excl_dirs: &[PathBuf],
    cwd: &Path,
) -> Snapshot {
    let paths = collect_paths(spec, excl_dirs, cwd);
    hash_all(&paths, excl_files, cwd).into_iter().collect()
}

/// Phase 1: collect every file path to hash (deduplicated by
/// exact path form; exclusions by file are applied in phase 2).
fn collect_paths(spec: &WatchSpec, excl_dirs: &[PathBuf], cwd: &Path) -> Vec<PathBuf> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out: Vec<PathBuf> = Vec::new();
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = spec.dirs.clone();
    while let Some(dir) = stack.pop() {
        let abs = absolutize_lexical(cwd, &dir);
        if excl_dirs.iter().any(|d| abs.starts_with(d)) {
            continue;
        }
        let key = std::fs::canonicalize(&dir).unwrap_or(abs);
        if !visited.insert(key) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            // file_type comes from the directory entry (d_type)
            // without a per-entry stat on most filesystems; fall
            // back to path probes only when it is unavailable.
            let path = entry.path();
            let is_dir = entry
                .file_type()
                .map_or_else(|_| path.is_dir(), |ft| ft.is_dir());
            if is_dir {
                let is_git = path
                    .file_name()
                    .is_some_and(|name| name == std::ffi::OsStr::new(".git"));
                if !is_git {
                    stack.push(path);
                }
            } else {
                let is_file = entry
                    .file_type()
                    .map_or_else(|_| path.is_file(), |ft| ft.is_file());
                if is_file && seen.insert(path.clone()) {
                    out.push(path);
                }
            }
        }
    }
    for file in &spec.files {
        if seen.insert(file.clone()) {
            out.push(file.clone());
        }
    }
    out
}

/// Phase 2: hash every collected path. Serial below the
/// threshold; parallel over the cached snapshot pool above it
/// (order-independent: results fold into a BTreeMap).
fn hash_all(
    paths: &[PathBuf],
    excl_files: &HashSet<PathBuf>,
    cwd: &Path,
) -> Vec<(PathBuf, (u64, u64))> {
    if paths.len() >= PAR_THRESHOLD
        && let Some(pool) = snapshot_pool()
    {
        use rayon::prelude::*;
        return pool.install(|| {
            paths
                .par_iter()
                .filter_map(|path| record_hash(path, excl_files, cwd))
                .collect()
        });
    }
    paths
        .iter()
        .filter_map(|path| record_hash(path, excl_files, cwd))
        .collect()
}

/// Process-lifetime pool for snapshot hashing (built once;
/// snapshots run for the whole watch lifetime at poll cadence,
/// unlike the per-batch pools the compile pipeline builds).
fn snapshot_pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().build().ok())
        .as_ref()
}

/// Hash one file (streaming FNV-1a; no whole-file allocation).
/// `None` for excluded files and any read failure (absent).
fn record_hash(
    path: &Path,
    excl_files: &HashSet<PathBuf>,
    cwd: &Path,
) -> Option<(PathBuf, (u64, u64))> {
    if excl_files.contains(&absolutize_lexical(cwd, path)) {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut len: u64 = 0;
    let mut buf = [0_u8; 8192];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                len = len.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
                for byte in &buf[..n] {
                    hash ^= u64::from(*byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
            Err(_) => return None,
        }
    }
    Some((path.to_path_buf(), (len, hash)))
}
