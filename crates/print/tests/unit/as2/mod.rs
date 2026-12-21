//! Unit tests for the AS2 printer (`ash-print::as2`, public API only).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod corpus_tests;
mod decl_tests;
mod expr_tests;
mod roundtrip_tests;
mod stmt_tests;
mod support;
mod synthetic_tests;
mod trivia_tests;
mod width_tests;
