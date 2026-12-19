//! Unit tests for the `swcdepends-cli` crate (one module per topic).

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

mod cli;
mod fixtures;
mod golden;
mod golden_config;
mod javahash_tree;
