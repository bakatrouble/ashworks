//! `flex-sdk-cli`: the Apache Flex SDK `bin/` command-line tools
//! in one crate (FLEX-238).
//!
//! Each tool that used to be its own `bin/<tool>-cli` crate now
//! lives here as one module (`asc`, `asdoc`, `compc`,
//! `copylocale`, `digest`, `fdb`, `fontswf`, `mxmlc`,
//! `swcdepends`), preserving its public `run` entry point, argv
//! semantics and exit codes. The historical binary names are
//! preserved as thin `[[bin]]` mains delegating to
//! [`dispatch::run_named`] by tool name, so
//! `target/release/<tool>` keeps working for scripts and the
//! golden harness. The modern `flex` front end is its own
//! crate, `flex-cli` (`bin/flex-cli`), which delegates here
//! for compilation. `asformat`/`aslint` are not Apache SDK
//! tools and do not live here: since FLEX-301 they are thin
//! mains in `flex-fmt-cli` (`bin/flex-fmt-cli`) over the
//! `flex-format`/`flex-lint` libraries.
//!
//! Deliberately NOT merged (see the FLEX-238 census comment):
//! `ffdec-cli` (LGPL-3.0-or-later; linking `ffdec-lib` here would
//! pull it into every consumer of this crate, including the
//! `flex-compiler` facade), `swf-inspect` (dev tool, consumed as
//! a library by `golden-harness`/`abc-*`), `abc-transplant`,
//! `abc-verify` and `flex-lsp` — all remain separate crates.

pub mod asc;
pub mod asdoc;
pub mod compc;
pub mod copylocale;
pub mod digest;
pub mod dispatch;
pub mod fdb;
pub mod fontswf;
pub mod mxmlc;
pub mod swcdepends;

/// Build a rayon pool with `threads` workers (FLEX-253
/// superseding directive: every seam in this crate executes
/// on a pool executor — `1` = pool of one worker, tiny/empty
/// inputs included; there is no sequential fallback path).
/// Build failure panics immediately with a clear message —
/// no retry, no fallback, no inline (ffdec-lib's
/// Builder+inline pattern differs for its explicit
/// 256MiB-stack workers).
#[expect(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
pub(crate) fn build_pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("FLEX-253: thread pool build failed; refusing inline fallback")
}

/// Resolve pool threads for a seam at `len` items
/// (`threads == 0` = rayon default; otherwise capped at the
/// item count, minimum 1).
pub(crate) fn resolve_threads(threads: usize, len: usize) -> usize {
    if threads == 0 {
        0
    } else {
        threads.min(len.max(1))
    }
}
