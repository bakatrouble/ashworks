//! Unit tests for `flex-lint` (public API only; moved with
//! the linter code from `flex-sdk-cli`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod lint_closeout_tests;
mod lint_semis_tests;
mod lint_subset2_tests;
mod lint_subset_tests;
mod lint_tests;
mod lint_trivia_tests;
mod trivia_tests;
