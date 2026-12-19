//! Unit tests for the `asformat`/`aslint` CLI adapters
//! (public API only; moved with the CLI code from
//! `flex-sdk-cli` in FLEX-301).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli_tests;
mod format_config_tests;
mod lint_cli_tests;
mod lint_config_tests;
mod lint_enum_tests;
mod lint_ignore_tests;
mod lint_int_tests;
mod lint_loadfiles_tests;
mod lint_mxml_tests;
mod lint_script_tests;
mod lint_semantic_tests;
mod lint_suppress_tests;
mod par_files_tests;
