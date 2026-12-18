//! Locate the reference binary Apache Flex SDK (FLEX-268).
//!
//! One rule for every test/example that needs the real Java SDK:
//! `$FLEX_HOME` when the user set it, else
//! `$HOME/Applications/apache-flex-sdk-4.16.1-bin`. Never
//! checkout-relative (the old `../../../../Applications/...`
//! joins only worked at shallow checkout depths and silently
//! skipped reference compares from `~/tmp/worktrees/wt-*`).
//!
//! This module only *locates* the SDK. It never writes the
//! process environment: callers pass `FLEX_HOME` /
//! `PLAYERGLOBAL_HOME` into reference-tool subprocesses
//! explicitly (the port binary must not inherit an ambient
//! `FLEX_HOME` — several compiler tests are sensitive to the
//! port resolving the real frameworks through it).

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Directory name of the reference binary SDK install.
pub const REFERENCE_SDK_DIRNAME: &str = "apache-flex-sdk-4.16.1-bin";

/// Canonical skip marker for reference-absent skips. `scripts/gate.sh`
/// fails the gate when the SDK exists at the standard path but any
/// test logged this marker (via `GOLDEN_SKIP_LOG`, see
/// [`log_reference_skip`]).
pub const SKIP_MARKER: &str = "SKIP reference SDK absent";

/// Env var naming the append-only skip log the gate inspects.
pub const SKIP_LOG_ENV: &str = "GOLDEN_SKIP_LOG";

static SKIP_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Candidate SDK homes in priority order: `$FLEX_HOME` (when set
/// and non-empty), then `$HOME/Applications/<dirname>`.
#[must_use]
pub fn reference_sdk_candidates() -> Vec<PathBuf> {
    let flex_home = std::env::var_os("FLEX_HOME").filter(|v| !v.is_empty());
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty());
    candidates_from(flex_home.as_deref(), home.as_deref())
}

/// Pure candidate construction (unit-testable without env races).
#[must_use]
pub fn candidates_from(
    flex_home: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(flex_home) = flex_home.filter(|v| !v.is_empty()) {
        out.push(PathBuf::from(flex_home));
    }
    if let Some(home) = home.filter(|v| !v.is_empty()) {
        out.push(
            PathBuf::from(home)
                .join("Applications")
                .join(REFERENCE_SDK_DIRNAME),
        );
    }
    out
}

/// First candidate that is an existing directory.
#[must_use]
pub fn reference_sdk_home() -> Option<PathBuf> {
    reference_sdk_candidates().into_iter().find(|p| p.is_dir())
}

/// `reference_sdk_home()/rel` when that path exists.
#[must_use]
pub fn reference_sdk_path(rel: &str) -> Option<PathBuf> {
    let path = reference_sdk_home()?.join(rel);
    path.exists().then_some(path)
}

/// [`reference_sdk_home`] with a visible skip when absent: logs
/// [`SKIP_MARKER`] (stderr + `GOLDEN_SKIP_LOG` append + counter)
/// and returns `None`. Callers `return` on `None`, skipping every
/// dependent assert too (FLEX-268: a skipped compare must not
/// fall through to side-effect asserts).
#[must_use]
pub fn reference_sdk_home_or_skip(context: &str) -> Option<PathBuf> {
    let Some(home) = reference_sdk_home() else {
        log_reference_skip(context);
        return None;
    };
    Some(home)
}

/// Standard install path under `$HOME` (even when absent), for
/// total functions that must return a path either way (examples,
/// bench fixtures): they log/skip at their own check site.
#[must_use]
pub fn standard_home_path() -> PathBuf {
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty());
    candidates_from(None, home.as_deref())
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from(REFERENCE_SDK_DIRNAME))
}

/// [`reference_sdk_home`], falling back to [`standard_home_path`].
#[must_use]
pub fn reference_sdk_home_lossy() -> PathBuf {
    reference_sdk_home().unwrap_or_else(standard_home_path)
}

/// [`reference_sdk_path`] with a visible skip when absent.
#[must_use]
pub fn reference_sdk_path_or_skip(context: &str, rel: &str) -> Option<PathBuf> {
    let Some(path) = reference_sdk_path(rel) else {
        log_reference_skip(context);
        return None;
    };
    Some(path)
}

/// Log the canonical skip when `value` is `None` (for callers
/// whose locate step carries an extra existence check, e.g. a
/// specific tool binary under the SDK home).
#[must_use]
pub fn or_skip<T>(value: Option<T>, context: &str) -> Option<T> {
    let Some(value) = value else {
        log_reference_skip(context);
        return None;
    };
    Some(value)
}

/// Record one reference-absent skip: bump the process counter,
/// mirror [`SKIP_MARKER`] to stderr, and append one line to the
/// gate's skip log when `GOLDEN_SKIP_LOG` names a file.
pub fn log_reference_skip(context: &str) {
    SKIP_COUNT.fetch_add(1, Ordering::SeqCst);
    let line = format!("{SKIP_MARKER}: {context}");
    eprintln!("{line}");
    if let Some(log) = std::env::var_os(SKIP_LOG_ENV).filter(|v| !v.is_empty())
        && let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Skips recorded by this process so far.
#[must_use]
pub fn reference_skip_count() -> usize {
    SKIP_COUNT.load(Ordering::SeqCst)
}
