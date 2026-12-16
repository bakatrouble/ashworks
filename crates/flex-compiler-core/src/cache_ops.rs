//! Cache-directory operations (slice 13, incremental.md gap 5):
//! on-disk size accounting and bounded eviction over the existing
//! layout (`entries/` generate payloads, `parsed/` parse payloads,
//! `analyzed/` analyze payloads, `index.v1` verdict index). Pure
//! functions of the directory contents: no new persisted state,
//! no format or key changes. See `docs/workflow/incremental.md`
//! gap 5 for the concurrency contract (atomic rename +
//! last-write-wins; no advisory lock — the index only feeds
//! verdicts, entry hits never consult it, and a lockfile without
//! an flock syscall would risk stale-lock liveness failures).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::cache_store::PersistentCache;

/// Entry subdirectories scanned by size accounting and pruning.
/// `index.v1` sits beside them and is accounted separately.
const ENTRY_SUBDIRS: [&str; 3] = ["entries", "parsed", "analyzed"];

/// On-disk size of one cache directory instance, computed from the
/// files actually present (`*.bin` entry payloads per subdir plus
/// `index.v1`). Orphaned `*.tmp-<pid>-<thread>` write temporaries from
/// killed compiles are not counted and are never pruned.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheDirSize {
    /// Bytes/files under `entries/` (generate payloads).
    pub generate_bytes: u64,
    pub generate_entries: u64,
    /// Bytes/files under `parsed/` (parse payloads).
    pub parsed_bytes: u64,
    pub parsed_entries: u64,
    /// Bytes/files under `analyzed/` (analyze payloads).
    pub analyzed_bytes: u64,
    pub analyzed_entries: u64,
    /// Bytes of `index.v1` (0 when absent).
    pub index_bytes: u64,
}

impl CacheDirSize {
    /// Total entry-payload bytes across all three subdirs — the
    /// quantity the prune size cap bounds (the index is excluded:
    /// it is rewritten from surviving entries after pruning).
    #[must_use]
    pub fn entry_bytes(&self) -> u64 {
        self.generate_bytes + self.parsed_bytes + self.analyzed_bytes
    }

    /// Total entry files across all three subdirs.
    #[must_use]
    pub fn entries(&self) -> u64 {
        self.generate_entries + self.parsed_entries + self.analyzed_entries
    }

    /// Whole-directory bytes including `index.v1`.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entry_bytes() + self.index_bytes
    }
}

/// Eviction policy for `PersistentCache::prune`: remove every
/// entry older than `max_age` first, then oldest-first (mtime,
/// then path for determinism) until entry bytes fit `max_bytes`.
/// `None` caps are unbounded; both `None` removes nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CachePrunePolicy {
    pub max_bytes: Option<u64>,
    pub max_age: Option<Duration>,
}

/// Outcome of one `PersistentCache::prune` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PruneReport {
    pub size_before: CacheDirSize,
    pub size_after: CacheDirSize,
    /// Entry files actually removed.
    pub files_removed: u64,
    /// Sum of the removed files' sizes at scan time.
    pub removed_bytes: u64,
}

struct EntryFile {
    path: PathBuf,
    bytes: u64,
    modified: SystemTime,
    /// Index into `ENTRY_SUBDIRS`: 0 generate, 1 parsed, 2 analyzed.
    kind: usize,
}

fn scan_entries(dir: &Path) -> Vec<EntryFile> {
    let mut files = Vec::new();
    for (kind, sub) in ENTRY_SUBDIRS.iter().enumerate() {
        let Ok(read) = std::fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "bin") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            files.push(EntryFile {
                path,
                bytes: meta.len(),
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                kind,
            });
        }
    }
    files
}

fn size_of(dir: &Path, files: &[EntryFile]) -> CacheDirSize {
    let mut size = CacheDirSize::default();
    for file in files {
        match file.kind {
            0 => {
                size.generate_bytes += file.bytes;
                size.generate_entries += 1;
            }
            1 => {
                size.parsed_bytes += file.bytes;
                size.parsed_entries += 1;
            }
            _ => {
                size.analyzed_bytes += file.bytes;
                size.analyzed_entries += 1;
            }
        }
    }
    size.index_bytes = std::fs::metadata(dir.join("index.v1")).map_or(0, |m| m.len());
    size
}

/// Drop `index.v1` lines whose generate entry no longer exists
/// (same line format `save_index` writes; entries are keyed by
/// the `{key:016x}.bin` filename). No-op when the index is absent.
fn rewrite_index(dir: &Path) {
    let index_path = dir.join("index.v1");
    let Ok(text) = std::fs::read_to_string(&index_path) else {
        return;
    };
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            fields.len() == 4
                && u64::from_str_radix(fields[1], 16)
                    .is_ok_and(|key| dir.join("entries").join(format!("{key:016x}.bin")).exists())
        })
        .map(str::to_string)
        .collect();
    lines.sort();
    crate::cache_store::write_atomic(&index_path, lines.join("\n").as_bytes());
}

impl PersistentCache {
    /// Size accounting for the cache rooted at `dir`, computed
    /// from the on-disk layout (no persisted state). A missing or
    /// partial directory reports zeros for the absent parts.
    #[must_use]
    pub fn dir_size(dir: &Path) -> CacheDirSize {
        size_of(dir, &scan_entries(dir))
    }

    /// Bounded eviction over the cache rooted at `dir` (see
    /// `CachePrunePolicy` for the order). Removed generate entries
    /// are dropped from `index.v1` in the same call; surviving
    /// entries keep hitting exactly as before, removed ones miss
    /// and heal on the next compile. Safe to run while another
    /// process compiles against the same directory: worst case a
    /// concurrent store re-creates pruned files or its index
    /// snapshot wins the last rename (verdict lines only — entry
    /// hits never consult the index).
    #[must_use]
    pub fn prune(dir: &Path, policy: &CachePrunePolicy) -> PruneReport {
        let mut files = scan_entries(dir);
        let size_before = size_of(dir, &files);
        files.sort_by(|a, b| (a.modified, &a.path).cmp(&(b.modified, &b.path)));
        let mut remaining = size_before.entry_bytes();
        let cutoff = policy
            .max_age
            .and_then(|age| SystemTime::now().checked_sub(age));
        let mut files_removed = 0u64;
        let mut removed_bytes = 0u64;
        let mut removed_generate = false;
        for file in &files {
            let expired = cutoff.is_some_and(|cut| file.modified < cut);
            let over_cap = policy.max_bytes.is_some_and(|cap| remaining > cap);
            if !expired && !over_cap {
                continue;
            }
            if std::fs::remove_file(&file.path).is_ok() {
                files_removed += 1;
                removed_bytes += file.bytes;
                remaining = remaining.saturating_sub(file.bytes);
                removed_generate |= file.kind == 0;
            }
        }
        if removed_generate {
            rewrite_index(dir);
        }
        PruneReport {
            size_after: Self::dir_size(dir),
            size_before,
            files_removed,
            removed_bytes,
        }
    }
}
