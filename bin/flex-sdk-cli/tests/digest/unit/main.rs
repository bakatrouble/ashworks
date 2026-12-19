//! Unit tests for the `digest-cli` crate (one module per topic).

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

mod catalog_mask;
mod cli;
mod fixtures;
mod golden;
