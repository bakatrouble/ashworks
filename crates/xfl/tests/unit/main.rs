//! Unit tests for the `flex-xfl` crate (one module per topic).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod corpus;
mod morph_hints;
mod publish_settings;
mod stored_morph;
mod text_run;
mod tlf_dynamic;
mod xfl;
mod xfl_blend;
mod xfl_component;
mod xfl_depth;
mod xfl_filter;
mod xfl_interior;
mod xfl_motion_object;
mod xfl_package;
mod xfl_package_name;
mod xfl_parallel;
mod xfl_primitive;
mod xfl_write_roundtrip;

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
