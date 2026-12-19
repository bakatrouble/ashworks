//! Unit/integration tests for `copylocale-cli`.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

mod common;
mod compile_trim;
mod copy_phase;
mod probe_compare;
mod usage;
