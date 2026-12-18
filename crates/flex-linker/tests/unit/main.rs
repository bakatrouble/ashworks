//! Unit tests for `flex-linker` (moved from `src/` per the layout rules).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod define_dedup;
mod emission_order;
mod emit_parallel;
mod framework;
mod inheritance;
mod link_assets_images;
mod link_assets_misc;
mod link_basic;
mod link_blessed;
mod link_collect;
mod link_common;
mod link_fxg;
mod link_movie;
mod link_report;
mod link_report_parse;
mod linker_fidelity;
mod movie_blessed;
mod movie_header;
mod movie_layout;
mod movie_repro;
mod postlink;
mod prepare_parallel;
mod prepare_parallel_large;
mod probe_as3type;
mod probe_graph;
mod probe_miscres;
mod registration;
mod report_order;
mod resource_bundles;
mod rsl_entries;
mod swf_parity;
mod swf_parity_masks;
mod why_linked;
mod why_linked_diff;

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
pub(crate) fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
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
