//! `flex-sdk-cli`: the Apache Flex SDK `bin/` command-line tools
//! in one crate (FLEX-238).
//!
//! Each tool that used to be its own `bin/<tool>-cli` crate now
//! lives here as one module (`asc`, `asdoc`, `asformat`, `compc`,
//! `copylocale`, `digest`, `fdb`, `flex`, `fontswf`, `mxmlc`,
//! `swcdepends`), preserving its public `run` entry point, argv
//! semantics and exit codes. The historical binary names are
//! preserved as thin `[[bin]]` mains delegating to
//! [`dispatch::run_named`] by tool name, so
//! `target/release/<tool>` keeps working for scripts and the
//! golden harness. The modern `flex` front end ([`flex`]) is the
//! multi-call surface over the `mxmlc`/`compc` pipelines.
//!
//! Deliberately NOT merged (see the FLEX-238 census comment):
//! `ffdec-cli` (LGPL-3.0-or-later; linking `ffdec-lib` here would
//! pull it into every consumer of this crate, including the
//! `flex-compiler` facade), `swf-inspect` (dev tool, consumed as
//! a library by `golden-harness`/`abc-*`), `abc-transplant`,
//! `abc-verify` and `flex-lsp` — all remain separate crates.

pub mod asc;
pub mod asdoc;
pub mod asformat;
pub mod compc;
pub mod copylocale;
pub mod digest;
pub mod dispatch;
pub mod fdb;
pub mod flex;
pub mod fontswf;
pub mod mxmlc;
pub mod swcdepends;

/// Run `f` on one spawned std worker thread and join it
/// (FLEX-253): the sequential fallback for this crate's
/// parallel seams (`jobs`/`threads <= 1`, tiny batches,
/// declines, pool build failure), so sequential execution
/// runs in the same environment as the rayon pool path
/// (pool builders here set no `stack_size`, so the std
/// spawned-thread default stack matches the rayon worker
/// default). The spawned thread is independent of any
/// enclosing pool (safe to block-join from a rayon worker;
/// never submit-and-wait on the same pool). Worker panics
/// resume on the caller via `resume_unwind`. A failed spawn
/// panics per `thread::scope` semantics.
pub(crate) fn run_on_worker<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    std::thread::scope(|scope| {
        let handle = scope.spawn(f);
        match handle.join() {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    })
}
