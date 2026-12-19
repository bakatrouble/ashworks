//! Unit tests for `flex-format` (public API only; moved with
//! the formatter code from `flex-sdk-cli` in FLEX-301).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod format_closeout_tests;
mod format_corpus_tests;
mod format_genco_tests;
mod format_mxml_corpus_tests;
mod format_mxml_tests;
mod format_semicolons_tests;
mod format_spacing_options_tests;
mod format_tests;
mod roundtrip_tests;
