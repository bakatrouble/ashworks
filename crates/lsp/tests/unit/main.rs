//! Unit tests for `flex-lsp` (public API only).
//!
//! Protocol tests drive the server through in-memory
//! read/write pairs: framed JSON-RPC in, framed JSON-RPC out.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod completion;
mod diagnostics_sync;
mod document_symbol;
mod documents_provider;
mod formatting;
mod framing;
mod harness;
mod hover_definition;
mod identifier_completion;
mod lifecycle;
mod mxml_script;
mod position_encodings;
mod positions;
mod project_check;
mod project_context;
mod project_watched;
mod references;
mod rename;
mod signature_help;
mod swc_symbols;
mod workspace_symbol;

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
