//! Unit tests for `bench-suite` fixtures (moved out of `src/` per the
//! layout rules). Hermetic: embedded sources only, no SDK checkout.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod fixtures;
