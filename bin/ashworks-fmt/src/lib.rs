//! `flex-fmt-cli`: the modern `asformat`/`aslint` tool
//! front ends.
//!
//! `asformat` and `aslint` are not Apache Flex SDK tools, so
//! they do not live in the legacy-compat `ashworks-compat`
//! crate. This crate owns only their clap argv surface
//! (spellings, help text, exit-code rendering — byte-
//! identical to the pre-extraction binaries) and delegates
//! to the argv-free runners in the `flex-format` /
//! `flex-lint` libraries, which own all behaviour. The
//! `[[bin]]` mains are thin forwards to [`cli::run`] /
//! [`lint_cli::run`], so `target/release/asformat` and
//! `target/release/aslint` keep working for scripts and
//! the golden harness.

pub mod cli;
pub mod lint_cli;

/// Interner-stats hook: with
/// `FLEX_IDS_STATS` set in the environment, print the
/// process-wide `flex-ids` interner footprint to `err`.
/// This mirrors the hook `ashworks-compat`'s dispatch applied
/// to every tool (these binaries included) before the
///  extraction; unset (the norm), it prints
/// nothing and compiled behavior is unchanged.
pub(crate) fn report_ids_stats(err: &mut dyn std::io::Write) {
    if std::env::var_os("FLEX_IDS_STATS").is_some() {
        let _ = writeln!(
            err,
            "flex-ids stats: distinct_symbols={} arena_bytes={}",
            flex_ids::symbol::distinct_count(),
            flex_ids::symbol::arena_bytes()
        );
    }
}
