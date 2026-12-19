//! `flex-sdk-cli`: the Apache Flex SDK `bin/` command-line tools
//! in one crate (FLEX-238).
//!
//! Each tool that used to be its own `bin/<tool>-cli` crate now
//! lives here as one module (`asc`, `asdoc`, `copylocale`,
//! `fdb`), preserving its public `run`
//! entry point, argv semantics and exit codes. The historical
//! binary names are preserved as thin `[[bin]]` mains
//! delegating to [`dispatch::run_named`] by tool name, so
//! `target/release/<tool>` keeps working for scripts and the
//! golden harness. The modern `flex` front end is its own
//! crate, `flex-cli` (`bin/flex-cli`), which delegates here
//! for compilation. `asformat`/`aslint` are not Apache SDK
//! tools and do not live here: since FLEX-301 they are thin
//! mains in `flex-fmt-cli` (`bin/flex-fmt-cli`) over the
//! `flex-format`/`flex-lint` libraries. Since FLEX-302 the
//! small tools `digest`/`fontswf`/`swcdepends` are thin
//! mains in `flex-small-cli` (`bin/flex-small-cli`) over the
//! `flex-digest`/`flex-fontswf`/`flex-swc-deps` libraries on
//! the `flex-cli-kit` contract, and `copylocale` is a thin
//! adapter here over the `flex-copylocale` library (its
//! bundle compile runs the `flex-compiler` crate's `compc`
//! pipeline). Since FLEX-289 the `mxmlc`/`compc` orchestration
//! lives in the `flex-compiler` library; this crate keeps only
//! the thin `[[bin]]` mains and [`dispatch`] forwarding to it.
//! Since FLEX-305 (cli C4') the `fdb` debugger logic
//! (protocol/session/commands, REPL) lives in the
//! `flex-fdb` library crate; this crate keeps the legacy
//! `fdb` argv/banner/stdin adapter ([`fdb`]) over it.
//!
//! Deliberately NOT merged (see the FLEX-238 census comment):
//! `ffdec-cli` (LGPL-3.0-or-later; linking `ffdec-lib` here would
//! pull it into every consumer of this crate, including the
//! `flex-compiler` facade), `swf-inspect` (dev tool, consumed as
//! a library by `golden-harness`/`abc-*`), `abc-transplant`,
//! `abc-verify` and `flex-lsp` — all remain separate crates.

pub mod asc;
pub mod asdoc;
pub mod copylocale;
pub mod dispatch;
pub mod fdb;

/// The crate's rayon pool helper (FLEX-253: every seam
/// executes on a pool executor — `1` = pool of one worker,
/// tiny/empty inputs included, no sequential fallback;
/// build failure panics). Since FLEX-302 the implementation
/// is `flex_cli_kit::pool`, shared with the kit-based tools;
/// call sites keep using `crate::build_pool`.
pub(crate) use flex_cli_kit::pool::build_pool;
