//! Cache-directory operations (slice 13, incremental.md gap 5):
//! on-disk size accounting and bounded eviction over the existing
//! layout (`entries/` generate payloads, `parsed/` parse payloads,
//! `analyzed/` analyze payloads, `index.v1` verdict index), plus
//! the shared `index.v1` read/format helpers the store's locked
//! merge (`cache_store::save_index`) uses. No new persisted
//! state, no format or key changes. Concurrency (FLEX-4 locking
//! slice): `prune` holds the cache-dir lock (`cache_lock`) for
//! its whole scan+delete+index-rewrite; entry payload writes
//! stay lock-free tmp+rename (atomic per entry). See
//! `docs/workflow/incremental.md` "Concurrent writers".

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::cache_lock::DirLock;
use crate::cache_store::{IndexEntry, PersistentCache};

/// Entry subdirectories scanned by size accounting and pruning.
/// `index.v1` sits beside them and is accounted separately.
const ENTRY_SUBDIRS: [&str; 3] = ["entries", "parsed", "analyzed"];

/// On-disk size of one cache directory instance, computed from the
/// files actually present (`*.bin` entry payloads per subdir plus
/// `index.v1`). Orphaned `*.tmp-<pid>-<thread>` write temporaries
/// from killed compiles are counted separately (`orphan_tmp_*`):
/// they never enter `entry_bytes` (the prune size cap bounds real
/// entries) but do count toward `total_bytes`, and `prune` sweeps
/// those older than the lock stale threshold (see `prune`).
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
    /// Orphaned write-temporary bytes (`*.tmp-<pid>-<thread>`
    /// files in the root and entry subdirs, from killed
    /// compiles). Excluded from `entry_bytes`; included in
    /// `total_bytes`.
    pub orphan_tmp_bytes: u64,
    /// Orphaned write-temporary file count (see `orphan_tmp_bytes`).
    pub orphan_tmp_files: u64,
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

    /// Whole-directory bytes including `index.v1` and orphaned
    /// write temporaries.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entry_bytes() + self.index_bytes + self.orphan_tmp_bytes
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
    /// Orphaned write temporaries swept this run (files older
    /// than the lock stale threshold; independent of the entry
    /// eviction policy — see `prune`).
    pub tmp_files_removed: u64,
    /// Sum of the swept temporaries' sizes at scan time.
    pub tmp_bytes_removed: u64,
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

/// Orphaned write temporaries (`write_atomic` siblings:
/// `<name>.tmp-<pid>-<ThreadId>`) in the cache root and entry
/// subdirs. A killed compile leaves these behind; a live one
/// holds its own only for the duration of one `fs::write`.
fn scan_tmps(dir: &Path) -> Vec<EntryFile> {
    let mut files = Vec::new();
    let mut dirs: Vec<PathBuf> = ENTRY_SUBDIRS.iter().map(|sub| dir.join(sub)).collect();
    dirs.push(dir.to_path_buf());
    for sub in &dirs {
        let Ok(read) = std::fs::read_dir(sub) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let is_tmp = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(".tmp-"));
            if !is_tmp {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            files.push(EntryFile {
                path,
                bytes: meta.len(),
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                kind: usize::MAX,
            });
        }
    }
    files
}

fn size_of(dir: &Path, files: &[EntryFile], tmps: &[EntryFile]) -> CacheDirSize {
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
    for tmp in tmps {
        size.orphan_tmp_bytes += tmp.bytes;
        size.orphan_tmp_files += 1;
    }
    size
}

/// Parse `index.v1` at `path` into the verdict map (missing or
/// malformed lines are skipped, as at `PersistentCache::open`).
/// Shared by the open-time load and the locked merge-save.
pub(crate) fn read_index(path: &Path) -> HashMap<String, IndexEntry> {
    let mut index = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return index;
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            continue;
        }
        let parse = |raw: &str| u64::from_str_radix(raw, 16).ok();
        if let (Some(key), Some(content_hash), Some(signature)) =
            (parse(fields[1]), parse(fields[2]), parse(fields[3]))
        {
            index.insert(
                unescape_name(fields[0]),
                IndexEntry {
                    key,
                    content_hash,
                    signature_hash: signature,
                },
            );
        }
    }
    index
}

/// Serialize a verdict map back to `index.v1` body bytes (sorted
/// lines, trailing newline omitted — the historical format).
pub(crate) fn index_body(index: &HashMap<String, IndexEntry>) -> String {
    let mut lines: Vec<String> = index
        .iter()
        .map(|(name, entry)| {
            format!(
                "{}\t{:016x}\t{:016x}\t{:016x}",
                escape_name(name),
                entry.key,
                entry.content_hash,
                entry.signature_hash
            )
        })
        .collect();
    lines.sort();
    lines.join("\n")
}

fn escape_name(name: &str) -> String {
    name.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

fn unescape_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Drop `index.v1` lines whose generate entry no longer exists
/// (entries are keyed by the `{key:016x}.bin` filename). No-op
/// when the index is absent. Caller must hold the cache-dir lock
/// (see `prune`): no concurrent index writer can interleave.
fn rewrite_index(dir: &Path) {
    let index_path = dir.join("index.v1");
    if !index_path.exists() {
        return;
    }
    let mut index = read_index(&index_path);
    index.retain(|_, entry| {
        dir.join("entries")
            .join(format!("{:016x}.bin", entry.key))
            .exists()
    });
    crate::cache_store::write_atomic(&index_path, index_body(&index).as_bytes());
}

impl PersistentCache {
    /// Size accounting for the cache rooted at `dir`, computed
    /// from the on-disk layout (no persisted state). A missing or
    /// partial directory reports zeros for the absent parts.
    #[must_use]
    pub fn dir_size(dir: &Path) -> CacheDirSize {
        size_of(dir, &scan_entries(dir), &scan_tmps(dir))
    }

    /// Bounded eviction over the cache rooted at `dir` (see
    /// `CachePrunePolicy` for the order). Removed generate entries
    /// are dropped from `index.v1` in the same call; surviving
    /// entries keep hitting exactly as before, removed ones miss
    /// and heal on the next compile. The whole scan+delete+
    /// rewrite runs under the cache-dir lock (`cache_lock`), so
    /// it serializes against concurrent compiles' index merges
    /// and other prunes; entry payloads are still written by
    /// compiles lock-free (tmp+rename), so a compile that renames
    /// an entry just before a prune scan may see that entry
    /// deleted and its later index line dangle — verdict-only,
    /// healed as a miss next run (entry hits never consult the
    /// index). If the lock cannot be acquired (timeout, or the
    /// directory does not exist), nothing is removed.
    ///
    /// Orphan sweep (FLEX-4 residuals): independent of the entry
    /// policy, write temporaries (`*.tmp-<pid>-<thread>`) older
    /// than the lock stale threshold (`cache_lock::STALE_AFTER`)
    /// are removed in the same locked section and counted in
    /// `tmp_files_removed`/`tmp_bytes_removed`. A live compile
    /// holds its tmp only for one `fs::write`, so anything that
    /// old is a killed compile's leftover; in the worst case a
    /// pathological >30 s write loses its rename and the entry
    /// heals as a miss next run (never a stale hit).
    #[must_use]
    pub fn prune(dir: &Path, policy: &CachePrunePolicy) -> PruneReport {
        let size_before = size_of(dir, &scan_entries(dir), &scan_tmps(dir));
        let Some(_lock) = DirLock::acquire(dir) else {
            return PruneReport {
                size_after: size_before,
                size_before,
                files_removed: 0,
                removed_bytes: 0,
                tmp_files_removed: 0,
                tmp_bytes_removed: 0,
            };
        };
        // Re-scan under the lock: entries may have landed while
        // waiting for a concurrent holder.
        let mut files = scan_entries(dir);
        let tmps = scan_tmps(dir);
        let size_before = size_of(dir, &files, &tmps);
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
        let tmp_cutoff = SystemTime::now().checked_sub(crate::cache_lock::STALE_AFTER);
        let mut tmp_files_removed = 0u64;
        let mut tmp_bytes_removed = 0u64;
        for tmp in &tmps {
            let stale = tmp_cutoff.is_some_and(|cut| tmp.modified < cut);
            if stale && std::fs::remove_file(&tmp.path).is_ok() {
                tmp_files_removed += 1;
                tmp_bytes_removed += tmp.bytes;
            }
        }
        PruneReport {
            size_after: Self::dir_size(dir),
            size_before,
            files_removed,
            removed_bytes,
            tmp_files_removed,
            tmp_bytes_removed,
        }
    }
}
