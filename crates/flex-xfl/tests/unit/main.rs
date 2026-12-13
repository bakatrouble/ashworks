//! Unit tests for the `flex-xfl` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod corpus;
mod xfl;
mod xfl_filter;
mod xfl_interior;
