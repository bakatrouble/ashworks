//! `ashworks`: the modern front end in its own crate.
//!
//! The `flex` module parses the modern surface with clap and
//! translates it to the exact argv the `mxmlc`/`compc` pipelines
//! in `ashworks-compat` consume, delegating compilation to those
//! pipelines directly — single-file truth, no second
//! implementation of the pipeline. `ashworks fmt` / `ashworks lint`
//! instead delegate to the `flex-format` / `flex-lint`
//! library runners (no `ashworks-compat` edge for formatting).
//! The remaining legacy tools are subcommands too (`asc`,
//! `doc`, `deps`, `digest`, `font`, `locale`, `debug`,
//! plus `--air` on the compiler surface), each delegating to
//! its library crate over the same typed/kit contract; the
//! former standalone `asformat`/`aslint`/`digest`/`fontswf`/
//! `swcdepends` binaries live on here as `fmt`/`lint`/
//! `digest`/`font`/`deps` (visible aliases `format` /
//! `fontswf` / `swcdepends`; legacy argv forwarded verbatim
//! where the modern surface does not represent a spelling).
//! The `ashworks` binary is a
//! thin `[[bin]]` main forwarding real stdio to [`flex::run`],
//! so `target/release/flex` keeps working for scripts and the
//! golden harness.

pub mod flex;
