//! Unit tests for the `ash-digest` crate (one module per
//! topic). The subprocess golden comparisons against the
//! reference SDK live in the `ashworks` test tree
//! (`digest_golden`), driving the `ashworks digest`
//! subcommand's legacy-argv forwarding.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli;
