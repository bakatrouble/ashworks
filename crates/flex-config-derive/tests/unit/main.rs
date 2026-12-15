//! `flex-config-derive` unit tests (public API only): a consumer
//! crate depends on `flex-config-derive` + `clap` + `serde` +
//! `flex-config` (the generic runtime), and one
//! `#[derive(FlexConfig)]` definition generates the clap, serde,
//! and merge/env surfaces.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod derive_smoke;
