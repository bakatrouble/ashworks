//! Unit tests for `asformat-cli` (public API only).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli_tests;
mod format_closeout_tests;
mod format_config_tests;
mod format_corpus_tests;
mod format_genco_tests;
mod format_mxml_corpus_tests;
mod format_mxml_tests;
mod format_semicolons_tests;
mod format_spacing_options_tests;
mod format_tests;
mod lint_cli_tests;
mod lint_closeout_tests;
mod lint_config_tests;
mod lint_enum_tests;
mod lint_ignore_tests;
mod lint_int_tests;
mod lint_loadfiles_tests;
mod lint_mxml_tests;
mod lint_script_tests;
mod lint_semantic_tests;
mod lint_semis_tests;
mod lint_subset2_tests;
mod lint_subset_tests;
mod lint_suppress_tests;
mod lint_tests;
mod lint_trivia_tests;
mod par_files_tests;
mod roundtrip_tests;
mod trivia_tests;
