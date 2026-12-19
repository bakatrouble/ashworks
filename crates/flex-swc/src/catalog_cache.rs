//! On-disk SWC catalog cache (FLEX-314 follow-up): default-on
//! persistent layer under the process-wide memo in
//! [`super::harvest`]. Directory resolution precedence and the
//! silent-fallback policy live on [`resolve_catalog_cache_dir`];
//! entries are keyed by SWC content SHA-256, written tmp+rename,
//! and decode-miss (then heal) on any inconsistency.

use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Subdirectory of the user cache holding catalog entries.
const CATALOG_CACHE_SUBDIR: &str = "catalogs";

/// Resolve the on-disk catalog cache directory from its inputs
/// (pure; [`catalog_cache_dir`] feeds it the process env and the
/// noted incremental-cache root).
///
/// Precedence, first match wins:
/// 1. `FLEX_CATALOG_CACHE` off (`off`/`0`/`false`/`no`, case- and
///    whitespace-insensitive) → `None` (disabled; in-memory only).
/// 2. `FLEX_CATALOG_CACHE_DIR` non-empty → that path verbatim.
/// 3. Noted `--incremental-cache-dir` root → `<root>/catalogs`
///    (the CLI cache surface shares its directory with the
///    per-unit cache, entries side by side).
/// 4. `XDG_CACHE_HOME` non-empty and absolute →
///    `$XDG_CACHE_HOME/flex-sdk-rs/catalogs`.
/// 5. `HOME` non-empty → `$HOME/.cache/flex-sdk-rs/catalogs`.
/// 6. Otherwise `None`.
///
/// A `None` result (or any later I/O failure in
/// [`disk_read`]/[`disk_write`]) silently disables the disk
/// layer — caching never fails a compile, mirroring
/// `PersistentCache::open` in flex-compiler-core.
#[must_use]
pub fn resolve_catalog_cache_dir(
    off_value: Option<&std::ffi::OsStr>,
    dir_override: Option<&std::ffi::OsStr>,
    noted_dir: Option<&Path>,
    xdg_cache_home: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
) -> Option<std::path::PathBuf> {
    if let Some(value) = off_value
        && catalog_cache_off(value)
    {
        return None;
    }
    if let Some(dir) = dir_override
        && !dir.is_empty()
    {
        return Some(std::path::PathBuf::from(dir));
    }
    if let Some(root) = noted_dir {
        return Some(root.join(CATALOG_CACHE_SUBDIR));
    }
    if let Some(xdg) = xdg_cache_home
        && !xdg.is_empty()
    {
        let xdg = std::path::PathBuf::from(xdg);
        if xdg.is_absolute() {
            return Some(xdg.join("flex-sdk-rs").join(CATALOG_CACHE_SUBDIR));
        }
    }
    let home = home?;
    if home.is_empty() {
        return None;
    }
    Some(
        std::path::PathBuf::from(home)
            .join(".cache")
            .join("flex-sdk-rs")
            .join(CATALOG_CACHE_SUBDIR),
    )
}

fn catalog_cache_off(value: &std::ffi::OsStr) -> bool {
    let text = value.to_string_lossy();
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "off" | "0" | "false" | "no"
    )
}

/// Recorded `--incremental-cache-dir` root (first call wins,
/// mirroring the compiler-core `note_flexlib` recording): the
/// CLI layer notes it before the first compile so
/// [`catalog_cache_dir`] can resolve `<root>/catalogs` when no
/// env override is set.
static NOTED_CACHE_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Record the incremental-cache root for catalog-dir resolution
/// (see [`resolve_catalog_cache_dir`] precedence 3). Later calls
/// are ignored.
pub fn note_catalog_cache_dir(dir: &Path) {
    let _ = NOTED_CACHE_DIR.set(dir.to_path_buf());
}

/// Resolved on-disk catalog cache directory for this process
/// (memoized: env and the noted root are fixed before the first
/// catalog build in every driver flow). `None` disables the disk
/// layer; reads/writes then degrade to the in-memory memo.
#[must_use]
pub fn catalog_cache_dir() -> Option<&'static std::path::Path> {
    static RESOLVED: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    RESOLVED
        .get_or_init(|| {
            resolve_catalog_cache_dir(
                std::env::var_os("FLEX_CATALOG_CACHE").as_deref(),
                std::env::var_os("FLEX_CATALOG_CACHE_DIR").as_deref(),
                NOTED_CACHE_DIR.get().map(std::path::PathBuf::as_path),
                std::env::var_os("XDG_CACHE_HOME").as_deref(),
                std::env::var_os("HOME").as_deref(),
            )
        })
        .as_deref()
}

/// Cache file for one SWC content hash: `<dir>/<sha256>.fcat`.
/// Files are keyed by the SHA-256 of the SWC bytes (plus the
/// codec schema inside the entry), so a changed SWC — or an
/// older compiler's entry — can never hit a stale catalog.
fn disk_cache_file(path: &Path) -> Option<std::path::PathBuf> {
    let dir = catalog_cache_dir()?;
    let bytes = std::fs::read(path).ok()?;
    Some(dir.join(format!("{}.fcat", crate::compute_sha256_hex(&bytes))))
}

/// Decoded disk-cache entry for `path` (`None` on any miss: no
/// cache dir, unreadable SWC/cache file, undecodable bytes).
pub(crate) fn disk_read(path: &Path) -> Option<Arc<abc_core::catalog::ClassCatalog>> {
    let file = disk_cache_file(path)?;
    let bytes = std::fs::read(file).ok()?;
    abc_core::catalog::decode_catalog(&bytes).map(Arc::new)
}

/// Best-effort store of a freshly built catalog. Writes go to a
/// per-process temp file renamed into place, so concurrent
/// compiler processes only ever observe complete entries (the
/// encoded bytes may differ in HashSet order only; every writer
/// encodes the same catalog). All failures are silent misses.
pub(crate) fn disk_write(path: &Path, catalog: &abc_core::catalog::ClassCatalog) {
    let Some(file) = disk_cache_file(path) else {
        return;
    };
    let Some(dir) = file.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let thread = std::thread::current().id();
    let tmp = file.with_extension(format!("fcat.tmp-{}-{thread:?}", std::process::id()));
    let bytes = abc_core::catalog::encode_catalog(catalog);
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}
