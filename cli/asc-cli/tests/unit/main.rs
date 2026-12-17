//! Unit/integration tests for `asc-cli`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli;
mod common;
mod compile;
mod compile_followups;
mod outputs;
mod phases;
mod probe_compare;
