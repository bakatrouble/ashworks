//! Unit tests for `asformat-cli` (public API only).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli_tests;
mod format_corpus_tests;
mod format_genco_tests;
mod format_mxml_corpus_tests;
mod format_mxml_tests;
mod format_tests;
mod lint_cli_tests;
mod lint_config_tests;
mod lint_ignore_tests;
mod lint_loadfiles_tests;
mod lint_suppress_tests;
mod lint_tests;
mod roundtrip_tests;
mod trivia_tests;
