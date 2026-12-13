//! Unit tests for the compc CLI (CLI/config/root phases).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod args;
mod deps;
mod digest;
mod factory;
mod order;
mod roots;
