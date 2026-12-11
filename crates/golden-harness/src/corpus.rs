//! Golden corpus manifest: the curated ~50-file compile-only corpus.
//!
//! Corpus manifest: `tests/corpus.tsv` (single source of truth;
//! `tests/collect_blessed.sh` reads it too). Tiers/kinds follow
//! `docs/workflow/inventory-corpus.md` §8.

use std::path::PathBuf;

/// One golden case: a single SDK-tree source compiled with blessed `mxmlc`.
#[derive(Debug, Clone)]
pub struct Case {
    /// Filesystem-safe short id; also the blessed dir name.
    pub name: &'static str,
    /// Inventory tier 0..=3.
    pub tier: u8,
    /// `mxml` | `as` | `css` | `fxg` | `xml` | `ant-xml` | `mxml-config`.
    pub kind: &'static str,
    /// Path relative to the SDK source checkout.
    pub src: &'static str,
    /// Optional comma-separated flags (currently: `swf-order-unstable`).
    pub flags: &'static str,
}

/// Raw manifest text; `tests/corpus.tsv` is authoritative.
pub const CORPUS_TSV: &str = include_str!("../../../tests/corpus.tsv");

/// Parse the manifest. Panics on malformed rows (fail fast: manifest bug).
#[must_use]
pub fn corpus() -> Vec<Case> {
    // `include_str!` keeps this file's directory as base even when pulled
    // into another crate via `#[path]`/`include!`, so the TSV travels along.
    let mut out = Vec::new();
    for (lineno, line) in CORPUS_TSV.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(
            cols.len() == 4 || cols.len() == 5,
            "corpus.tsv line {}: want 4-5 tab columns, got {}",
            lineno + 1,
            cols.len()
        );
        // Leak: cases are `&'static str` so tests stay dependency-free.
        let leak = |s: &str| -> &'static str { Box::leak(s.to_owned().into_boxed_str()) };
        out.push(Case {
            name: leak(cols[0]),
            tier: cols[1]
                .parse()
                .unwrap_or_else(|_| panic!("bad tier line {}", lineno + 1)),
            kind: leak(cols[2]),
            src: leak(cols[3]),
            flags: leak(cols.get(4).copied().unwrap_or("")),
        });
    }
    out
}

/// Workspace root: walk up from this crate's manifest dir until the
/// `tests/corpus.tsv` marker appears (works from any crate in the workspace).
#[must_use]
pub fn workspace_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join("tests").join("corpus.tsv").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "workspace root not found (no tests/corpus.tsv above CARGO_MANIFEST_DIR)"
        );
    }
}

/// SDK source checkout (`apache-flex-sdk-4.16.1-src` in-tree by default,
/// overridable with `FLEX_SDK_SRC`).
#[must_use]
pub fn sdk_src_dir() -> PathBuf {
    match std::env::var("FLEX_SDK_SRC") {
        Ok(p) => PathBuf::from(p),
        Err(_) => workspace_root().join("apache-flex-sdk-4.16.1-src"),
    }
}

/// Blessed corpus root: `tests/blessed`.
#[must_use]
pub fn blessed_dir() -> PathBuf {
    workspace_root().join("tests").join("blessed")
}

/// Blessed per-case dir: `tests/blessed/cases/<name>`.
#[must_use]
pub fn case_dir(name: &str) -> PathBuf {
    blessed_dir().join("cases").join(name)
}

/// Read a blessed file; `None` when the corpus has no such artifact yet.
#[must_use]
pub fn read_blessed(relative: &str) -> Option<Vec<u8>> {
    let path = blessed_dir().join(relative);
    std::fs::read(path).ok()
}
