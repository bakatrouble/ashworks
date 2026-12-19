//! Unit tests for `flex-as2` (public API only; out of `src/` per
//! the layout rules). Lexer unit tests are adapted from Rascal
//! 0.3.6 `crates/rascal/src/internal/as2/lexer/tests.rs`
//! (Copyright (c) 2025 Nathan Adams, Apache-2.0 — see
//! `tests/fixtures/README.md`); the parity tests compare against
//! the Rascal-generated oracle fixtures.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod codegen_tests;
mod diag_tests;
mod hir_tests;
mod lexer_tests;
mod parity_tests;
mod parser_tests;
mod provider_tests;

/// Runtime manifest-dir lookup (FLEX-262: never bake the
/// manifest dir at compile time — reflink-copied targets would
/// carry the wrong checkout). `cargo test`/nextest
/// set `CARGO_MANIFEST_DIR` per test binary at run time; fall back
/// to walking up from the cwd.
pub(crate) fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap();
    loop {
        let candidate = dir.join("crates/flex-as2/Cargo.toml");
        if candidate.exists() {
            return dir.join("crates/flex-as2");
        }
        if !dir.pop() {
            return dir;
        }
    }
}
