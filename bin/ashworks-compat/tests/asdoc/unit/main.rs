//! Unit tests for the asdoc CLI (extraction, emitters, CLI wiring).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod ancestry;
mod ancestry2;
mod body;
mod body2;
mod body_mxml;
mod builtins;
mod builtins2;
mod castwarn;
mod cli;
mod coercion;
mod compile;
mod compile_missing_references;
mod conflict;
mod conflict2;
mod conflict3;
mod e2e;
mod emit;
mod extract;
mod forin;
mod inherit;
mod lint;
mod lint2;
mod lint3;
mod litdefault;
mod par235;
mod paramdefault;
mod parpool;
mod pipeline;
mod shapes;
mod swc;
mod swcinput;

/// Absolute path of a `tests/fixtures/…` file.
pub(crate) fn fixture(rel: &str) -> std::path::PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/asdoc/fixtures")
        .join(rel)
}

/// Fresh per-test scratch directory under the system temp dir.
pub(crate) fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("asdoc-cli-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
