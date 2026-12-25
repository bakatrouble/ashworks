//! `flex-compiler` facade tests (public API only): end-to-end
//! compiles through [`ash_compiler::compile`] /
//! [`ash_compiler::compile_argv`], hermetic minimal-config fixtures
//! in the pattern of the mxmlc check-mode tests.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod as2;
mod compile;
mod config_gap;
mod producer_records;
mod semantic_records;
mod typed_api;
