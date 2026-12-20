//! `flex-small-cli`: thin mains for the small legacy tools
//! (`digest`, `fontswf`, `swcdepends`), following the
//! `flex-fmt-cli` precedent.
//!
//! The tool logic lives in the `flex-digest`, `flex-fontswf`
//! and `flex-swc-deps` library crates on the shared
//! `flex-cli-kit` invocation/exit-code contract; this crate
//! owns only the historical binary names (thin mains over
//! [`flex_cli_kit::run_main`]) and the post-run
//! `FLEX_IDS_STATS` measurement hook the legacy dispatch
//! applied to every tool. `copylocale` is not here: its
//! in-process bundle compile still runs the legacy `compc`
//! pipeline, so its binary stays in `ashworks-compat` as a thin
//! adapter over the `flex-copylocale` library until the
//! `compc` kit port.

use flex_cli_kit::{ExitCode, Invocation};

/// `digest` over the invocation, plus the ids-stats hook.
pub fn run_digest(inv: &mut Invocation<'_>) -> ExitCode {
    let code = flex_digest::run(inv);
    report_ids_stats(inv.stderr());
    code
}

/// `fontswf` over the invocation, plus the ids-stats hook.
pub fn run_fontswf(inv: &mut Invocation<'_>) -> ExitCode {
    let code = flex_fontswf::run(inv);
    report_ids_stats(inv.stderr());
    code
}

/// `swcdepends` over the invocation, plus the ids-stats hook.
pub fn run_swcdepends(inv: &mut Invocation<'_>) -> ExitCode {
    let code = flex_swc_deps::run(inv);
    report_ids_stats(inv.stderr());
    code
}

/// Interner-stats hook: with
/// `FLEX_IDS_STATS` set in the environment, print the
/// process-wide `flex-ids` interner footprint to `err`.
/// This mirrors the hook `ashworks-compat`'s dispatch applied
/// to every tool before the extraction; unset
/// (the norm), it prints nothing and compiled behavior is
/// unchanged.
fn report_ids_stats(err: &mut dyn std::io::Write) {
    if std::env::var_os("FLEX_IDS_STATS").is_some() {
        let _ = writeln!(
            err,
            "flex-ids stats: distinct_symbols={} arena_bytes={}",
            flex_ids::symbol::distinct_count(),
            flex_ids::symbol::arena_bytes()
        );
    }
}
