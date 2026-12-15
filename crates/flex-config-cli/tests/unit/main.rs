//! `flex-config-cli` unit tests (public API only).
//!
//! The equivalence guardrail parses the same argv against the current
//! `mxmlc-cli` `Args` (dev-dependency oracle) and this crate's unified
//! definition, requiring identical values or identical rejection.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod env_merge;
mod equivalence;
mod equivalence_cases;
mod equivalence_map;
mod meta_coherence;
mod toml_roundtrip;
