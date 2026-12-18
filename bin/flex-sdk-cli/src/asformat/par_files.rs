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
//! before this parallelization; that interleaved loop runs
//! on one spawned worker with buffered writers (FLEX-253,
//! [`serial_buffered`]). Fewer than two files, `--threads
//! <= 1`, and rayon pool build failure instead capture on
//! one spawned worker and replay in argv order here —
//! observably identical for duplicate-free lists.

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
/// order. Returns `None` — the caller runs its interleaved
/// serial loop via [`serial_buffered`] — only for duplicate
/// paths (the rewrite/re-read interleave is semantic).
/// Fewer than two files, `threads <= 1`, and pool build
/// failure capture on one spawned worker instead of inline
/// (FLEX-253); duplicate-free capture-all + ordered replay
/// is observably identical to the old interleaved loop in
/// those cases (see the module doc).
pub fn indexed_parallel<T, F>(files: &[PathBuf], threads: usize, work: F) -> Option<Vec<T>>
where
    T: Send,
    F: Fn(&Path) -> T + Send + Sync,
{
    if has_duplicate_paths(files) {
        return None;
    }
    if files.is_empty() {
        return Some(Vec::new());
    }
    if threads <= 1 || files.len() < 2 {
        return Some(crate::run_on_worker(|| {
            files.iter().map(|path| work(path)).collect()
        }));
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.min(files.len()))
        .build()
        .ok();
    match pool {
        Some(pool) => Some(pool.install(|| {
            use rayon::prelude::*;
            files.par_iter().map(|path| work(path)).collect()
        })),
        None => Some(crate::run_on_worker(|| {
            files.iter().map(|path| work(path)).collect()
        })),
    }
}

/// Run the interleaved serial capture+replay loop for
/// duplicate paths on one spawned worker (FLEX-253),
/// buffering writer output in memory: `run_one` does one
/// file's capture+replay (including any write-back) into
/// the buffers and returns its two outcome flags. Returns
/// the buffered stdout bytes, stderr bytes, and the OR of
/// each flag across files; the caller flushes the buffers
/// to the real writers in order. File write-backs stay
/// interleaved with captures on the worker, so a later
/// duplicate occurrence re-reads the rewritten file
/// exactly as the inline loop did.
pub(crate) fn serial_buffered<F>(
    files: &[PathBuf],
    mut run_one: F,
) -> (Vec<u8>, Vec<u8>, bool, bool)
where
    F: FnMut(&Path, &mut Vec<u8>, &mut Vec<u8>) -> (bool, bool) + Send,
{
    crate::run_on_worker(|| {
        let mut out_buf = Vec::new();
        let mut err_buf = Vec::new();
        let mut flag_a = false;
        let mut flag_b = false;
        for path in files {
            let (a, b) = run_one(path, &mut out_buf, &mut err_buf);
            flag_a |= a;
            flag_b |= b;
        }
        (out_buf, err_buf, flag_a, flag_b)
    })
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
