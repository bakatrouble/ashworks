//! Unit tests for `flex-css` (public API only; see `src/` for the code).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod check;
mod r#gen;
mod gen_advanced;
mod gen_effects;
mod gen_embeds;
mod matching;
mod parse;
mod probe_bigres;
mod probe_sweep;
mod selector;
mod value;
