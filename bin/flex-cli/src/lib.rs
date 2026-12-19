//! `flex-cli`: the modern `flex` front end in its own crate.
//!
//! The `flex` module parses the modern surface with clap and
//! translates it to the exact argv the `mxmlc`/`compc` pipelines
//! in `flex-sdk-cli` consume, delegating compilation to those
//! pipelines directly — single-file truth, no second
//! implementation of the pipeline. `flex fmt` / `flex lint`
//! instead delegate to the `flex-format` / `flex-lint`
//! library runners (no `flex-sdk-cli` edge for formatting).
//! The remaining legacy tools are subcommands too (FLEX-308:
//! `asc`, `doc`, `deps`, `digest`, `font`, `locale`, `debug`,
//! plus `--air` on the compiler surface), each delegating to
//! its library crate over the same typed/kit contract.
//! The `flex` binary is a
//! thin `[[bin]]` main forwarding real stdio to [`flex::run`],
//! so `target/release/flex` keeps working for scripts and the
//! golden harness.

pub mod flex;
