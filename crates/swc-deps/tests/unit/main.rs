//! Unit tests for the `ash-swc-deps` crate (one module per
//! topic). The subprocess golden comparisons against the
//! reference SDK live in the `ashworks` test tree
//! (`swcdepends_golden*`), driving the `ashworks deps`
//! subcommand's legacy-argv forwarding.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cli;
mod javahash_tree;
