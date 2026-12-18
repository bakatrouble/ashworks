//! Shared per-file run plumbing for the `asformat`/`aslint`
//! command lines: file-argument expansion, `--threads`
//! resolution, and indexed parallel capture with ordered
//! replay (FLEX-236).
//!
//! The serial loops this replaces interleaved per-file work
//! (read, parse/render, write to the shared stdout/stderr)
//! in argv order. The parallel path separates the two phases:
//! workers only *capture* — per-file stdout/stderr bytes plus
//! the outcome — into indexed results (rayon's indexed
//! `collect` returns them in input order regardless of
//! completion order), and the calling thread *replays* the
//! captures to the real writers in argv order. Workers never
//! touch shared writer state or the filesystem for writes.
//!
//! Equivalence: for a duplicate-free file list each capture
//! is a pure function of that file's on-disk bytes and the
//! shared read-only options; no capture reads another file's
//! output. The formatter's `--write-files` bytes are recorded
//! by the capture and applied by replay in argv order, so
//! final file contents, stdout/stderr concatenation, and the
//! aggregated exit flags match the serial loop exactly.
//!
//! Duplicates decline to serial: when the expanded file list
//! contains the same path twice (lexically or after
//! canonicalization, e.g. `./A.as` vs `A.as`, or a directory
//! walk overlapping an explicit file), the serial loop runs
//! capture+replay interleaved per file, so a `--write-files`
//! rewrite is re-read by the next occurrence exactly as
//! before this parallelization. Fewer than two files, or
//! `--threads <= 1`, likewise take the serial loop, as does a
//! rayon pool that fails to build.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Default worker count: available parallelism capped at 16
/// (mirrors `ffdec-cli`'s documented `--threads` default).
#[must_use]
pub(crate) fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 16))
}

/// Resolves a `--threads` value: `0` (or omitted) is the
/// capped default, any other value passes through (`1`
/// selects the serial loop).
#[must_use]
pub fn resolve_threads(requested: Option<usize>) -> usize {
    match requested {
        Some(0) | None => default_threads(),
        Some(n) => n,
    }
}

/// Whether the expanded list names one file twice. The key
/// is the canonical path when it resolves (catching `./A.as`
/// vs `A.as` and symlink aliases conservatively), else the
/// path as written.
#[must_use]
pub fn has_duplicate_paths(files: &[PathBuf]) -> bool {
    let mut seen: HashSet<PathBuf> = HashSet::with_capacity(files.len());
    files.iter().any(|path| {
        let key = path.canonicalize().unwrap_or_else(|_| path.clone());
        !seen.insert(key)
    })
}

/// Run `work` over `files` on a rayon pool capped at
/// `min(threads, files.len())`, returning results in input
/// order. Returns `None` — the caller runs its serial
/// loop — when parallel execution is declined: fewer than
/// two files, `threads <= 1`, duplicate paths, or a pool
/// that fails to build.
pub fn indexed_parallel<T, F>(files: &[PathBuf], threads: usize, work: F) -> Option<Vec<T>>
where
    T: Send,
    F: Fn(&Path) -> T + Send + Sync,
{
    if threads <= 1 || files.len() < 2 || has_duplicate_paths(files) {
        return None;
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.min(files.len()))
        .build()
        .ok()?;
    let results = pool.install(|| {
        use rayon::prelude::*;
        files.par_iter().map(|path| work(path)).collect()
    });
    Some(results)
}

/// One file's captured stdout/stderr bytes, replayed to the
/// real writers (in argv order) after parallel capture.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub(crate) struct CapturedOutput {
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

impl CapturedOutput {
    /// Write the captured bytes to the real writers. Stdout
    /// goes first, matching the serial per-file order (the
    /// formatter lists/formats to stdout before any stderr a
    /// later write-back can produce).
    pub(crate) fn replay(&self, stdout: &mut dyn Write, stderr: &mut dyn Write) {
        let _ = stdout.write_all(&self.stdout);
        let _ = stderr.write_all(&self.stderr);
    }
}

/// Expand one argument into `.as`/`.mxml` files. An explicit
/// file with any other extension is an error; inside a
/// directory only `.as`/`.mxml` files are collected (sorted).
/// `verb` is the unsupported-file message tail ("are
/// formatted" / "are linted") each binary has always used.
pub(crate) fn collect(path: &Path, verb: &str, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_dir() {
        collect_dir(path, out)
    } else if path.is_file() {
        if has_source_ext(path) {
            out.push(path.to_path_buf());
            Ok(())
        } else {
            Err(format!(
                "{}: unsupported file (only .as and .mxml {verb})",
                path.display()
            ))
        }
    } else {
        Err(format!("{}: no such file or directory", path.display()))
    }
}

fn has_source_ext(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "as" || ext == "mxml")
}

fn collect_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let read = std::fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    for entry in read {
        let entry = entry.map_err(|err| format!("{}: {err}", dir.display()))?;
        entries.push(entry.path());
    }
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            collect_dir(&entry, out)?;
        } else if has_source_ext(&entry) {
            out.push(entry);
        }
    }
    Ok(())
}
