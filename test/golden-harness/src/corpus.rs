//! Corpus manifest: the curated compile-only source set.
//!
//! Corpus manifest: `tests/corpus.tsv` (single source of truth;
//! `tests/collect_blessed.sh` reads it too). Tiers/kinds follow
//! `docs/workflow/inventory-corpus.md` §8.

use std::path::PathBuf;

/// One case: a single SDK-tree source compiled with the reference `mxmlc`.
#[derive(Debug, Clone)]
pub struct Case {
    /// Filesystem-safe short id; also the artifact dir name.
    pub name: &'static str,
    /// Inventory tier 0..=3.
    pub tier: u8,
    /// `mxml` | `as` | `css` | `fxg` | `xml` | `ant-xml` | `mxml-config`.
    pub kind: &'static str,
    /// Path relative to the SDK source checkout.
    pub src: &'static str,
    /// Optional comma-separated flags (`swf-order-unstable`, `pkg:<dir>`,
    /// `root:<sdk-rel-prefix>`, `sib:<glob>[=<dest-dir>]`,
    /// `sourcepath:<workdir-rel-entry>`, `asset:<src>=<dest>`).
    pub flags: &'static str,
}

pub use crate::corpus_stage::{
    AssetSpec, SiblingSpec, glob_match, normalize_rel, rel_diff, segment_match,
};

impl Case {
    /// Package-form staging dirs from `pkg:<dir>` flags (see
    /// `tests/corpus.tsv`): every `.fxg` sibling of the case source is
    /// staged into each dir under the compile workdir.
    #[must_use]
    pub fn pkg_sibling_dirs(&self) -> Vec<&'static str> {
        self.flags
            .split(',')
            .filter_map(|flag| flag.strip_prefix("pkg:"))
            .collect()
    }

    /// Extra `-source-path` entries from `sourcepath:<entry>` flags
    /// (workdir-relative, repeatable): appended as
    /// `-source-path+=<entry>` compiler args by every corpus runner
    /// (reference, port parity, bless/coverage shells). Leading-slash
    /// embed sources resolve against these roots
    /// (`EmbedUtil.java:60-72`).
    #[must_use]
    pub fn source_path_entries(&self) -> Vec<&'static str> {
        self.flags
            .split(',')
            .filter_map(|flag| flag.strip_prefix("sourcepath:"))
            .collect()
    }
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

/// Package dir of the running test binary, looked up at run time.
///
/// Cargo test/nextest set `CARGO_MANIFEST_DIR` in the test-binary
/// environment, so reflink-copied target dirs reuse binaries without
/// stale compile-time-baked checkout paths (FLEX-262). Never bake
/// the manifest dir with the compile-time env macro in test code.
/// Fallback for direct binary execution: nearest cwd ancestor
/// holding a `Cargo.toml` (run from inside the package).
#[must_use]
pub fn manifest_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}

/// Built-binary path from a `CARGO_BIN_EXE_<name>` variable
/// (cargo test/nextest set it at run time; same rule as
/// [`manifest_dir`]: never bake it at compile time).
#[must_use]
pub fn bin_exe(var_name: &str) -> PathBuf {
    match std::env::var(var_name) {
        Ok(path) => PathBuf::from(path),
        Err(error) => panic!("{var_name} not set ({error}); run via cargo test/nextest"),
    }
}

/// Workspace root: walk up from the running package's manifest dir
/// until the `tests/corpus.tsv` marker appears (works from any
/// crate in the workspace).
#[must_use]
pub fn workspace_root() -> PathBuf {
    let mut dir = manifest_dir();
    loop {
        if dir.join("tests").join("corpus.tsv").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "workspace root not found (no tests/corpus.tsv above the package dir)"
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

/// Root of the reference artifacts.
#[must_use]
pub fn blessed_dir() -> PathBuf {
    workspace_root().join("tests").join("blessed")
}

/// Reference artifacts for one case.
#[must_use]
pub fn case_dir(name: &str) -> PathBuf {
    blessed_dir().join("cases").join(name)
}

/// Read a reference artifact; `None` when it does not exist.
#[must_use]
pub fn read_blessed(relative: &str) -> Option<Vec<u8>> {
    let path = blessed_dir().join(relative);
    std::fs::read(path).ok()
}
