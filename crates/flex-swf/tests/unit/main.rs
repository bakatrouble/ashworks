//! Unit tests for the `flex-swf` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod limits;
mod probe_resid;
mod probe_tags;
mod probe_values;
mod raw;
mod roundtrip;
mod stub;
mod write;
