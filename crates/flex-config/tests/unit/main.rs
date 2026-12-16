//! Unit tests for `flex-config` (moved out of `src/` per the layout rules).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod benchmark_config;
mod compat;
mod config;
mod convert;
mod convert_roundtrip;
mod convert_values;
mod defs;
mod locale;
mod normalize;
mod probe_config_exceptions;
mod probe_tools;
mod probe_utilconf;
mod strict;
mod system;
mod wire;
