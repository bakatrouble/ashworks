//! Cross-process advisory lock for one incremental-cache
//! directory (FLEX-4 cache ops/locking slice): a std-only
//! `create_new` lockfile spin-lock with token-checked release and
//! age-based stale recovery. The workspace forbids `unsafe_code`
//! (`Cargo.toml` lints), so an `flock` syscall would need a new
//! dependency; `create_new` is atomic on every platform std
//! supports and needs none. The lock guards only short
//! read-modify-write sections over `index.v1` (locked merge in
//! `cache_store::save_index`, whole-scan in `cache_ops::prune`) —
//! never a whole compile — so concurrent builds still proceed in
//! parallel and only their index snapshots serialize.
//!
//! Liveness: a holder killed mid-section leaves the lockfile
//! behind. Contenders steal a lock whose mtime is older than
//! [`STALE_AFTER`] (re-verifying mtime+size so two stealers cannot
//! both remove a fresher lock), and give up after
//! [`ACQUIRE_TIMEOUT`] (> `STALE_AFTER`, so a lock abandoned just
//! after acquisition is still stealable inside one acquire).
//! Release removes the file only when its content still carries
//! this guard's token, so a stolen-then-released guard cannot
//! delete a successor's lock.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Lockfile name at the cache root (not counted by `dir_size`,
/// which only scans the entry subdirs and `index.v1`).
pub(crate) const LOCK_FILE_NAME: &str = "cache.lock";

/// A lockfile untouched this long is treated as abandoned by a
/// killed holder and may be stolen. Critical sections are index
/// rewrites (milliseconds) or one prune scan; 30 s is far above
/// either, far below any human-noticed hang.
pub(crate) const STALE_AFTER: Duration = Duration::from_secs(30);

/// Total wait budget for one acquisition before giving up
/// (`None`): callers fall back to the pre-lock behavior (skip the
/// index save / no-op prune) rather than failing the compile.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(40);

/// Poll cadence while spinning on a live holder.
const POLL: Duration = Duration::from_millis(5);

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(0);

/// Guard for the cache-dir lock; dropping it releases the lock.
pub(crate) struct DirLock {
    path: PathBuf,
    token: String,
}

impl DirLock {
    /// Acquire the lock for `dir`, spinning until the holder
    /// releases, a stale lock can be stolen, or the timeout
    /// expires. `None` on timeout or when the lockfile cannot be
    /// created at all (missing/unwritable cache dir).
    pub(crate) fn acquire(dir: &Path) -> Option<Self> {
        let path = dir.join(LOCK_FILE_NAME);
        let deadline = Instant::now() + ACQUIRE_TIMEOUT;
        loop {
            if Instant::now() >= deadline {
                return None;
            }
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    let token = new_token();
                    // Best effort: an empty lockfile still locks;
                    // the token only protects release (see Drop).
                    let _ = file.write_all(token.as_bytes());
                    return Some(Self { path, token });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if !steal_if_stale(&path) {
                        std::thread::sleep(POLL);
                    }
                }
                Err(_) => return None,
            }
        }
    }
}

fn new_token() -> String {
    let n = NEXT_TOKEN.fetch_add(1, Ordering::SeqCst);
    format!(
        "{}:{}:{:?}:{n}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
        std::thread::current().id()
    )
}

/// Remove `path` iff it still looks abandoned: mtime older than
/// [`STALE_AFTER`] at both-stat-checks, same size (guards against
/// a successor having replaced it between the stats). Returns
/// `true` when the caller should retry creation immediately (lock
/// gone or just stolen).
fn steal_if_stale(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return true; // vanished (or never readable): retry create
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let stale = SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age > STALE_AFTER);
    if !stale {
        return false;
    }
    let Ok(again) = std::fs::metadata(path) else {
        return true;
    };
    if again.modified().ok() == Some(modified) && again.len() == meta.len() {
        let _ = std::fs::remove_file(path);
        true
    } else {
        false
    }
}

impl Drop for DirLock {
    fn drop(&mut self) {
        // Token-checked release: if our lock was stolen as stale
        // and a successor now holds the path, its token differs
        // and the file is left alone.
        if std::fs::read_to_string(&self.path).is_ok_and(|body| body.trim() == self.token) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
