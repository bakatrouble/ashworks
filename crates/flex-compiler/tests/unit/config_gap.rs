//! FLEX-316 slice-2 gap guard: every compiler-affecting (`A`)
//! canonical in the live mxmlc `OptionDef` table must be typed
//! in `flex_config::FlexConfig` (via `TYPED_CANONICALS`), driving
//! the field list from the table instead of a hand-kept roster.
//! The `B`-category driver knobs (spike §2) stay front-end state
//! by design and are listed here as the explicit exception set.

use std::collections::BTreeSet;

use flex_compiler::mxmlc::cli::config_args::all_option_defs;
use flex_config::FlexConfig;

/// Spike §2 category B (18 driver/invocation/output knobs):
/// deliberately NOT `FlexConfig` fields.
const DRIVER_KNOBS: &[&str] = &[
    "check",
    "configname",
    "convert-config",
    "convert-kind",
    "convert-main",
    "diagnostics-format",
    "diagnostics-output",
    "dump-config",
    "flexlib",
    "help",
    "incremental-cache-dir",
    "jobs",
    "link-report",
    "load-config",
    "project",
    "target",
    "version",
    "watch",
];

/// Canonicals `FlexConfig` types that the mxmlc table spells
/// through shared groups (`target-player`/`swf-version`/`output`
/// live in `flex_config::defs` groups whose rows carry them, so
/// they do appear in the table; this list only absorbs rows the
/// table represents under a different canonical key).
const TABLE_ALIASES: &[&str] = &[];

#[test]
fn compiler_affecting_canonicals_are_all_typed_in_flex_config() {
    let typed: BTreeSet<&str> = FlexConfig::TYPED_CANONICALS.iter().copied().collect();
    let knobs: BTreeSet<&str> = DRIVER_KNOBS.iter().copied().collect();
    let mut untyped: Vec<&str> = Vec::new();
    let mut canonicals: BTreeSet<&str> = BTreeSet::new();
    for def in all_option_defs() {
        if def.skip || def.canonical.is_empty() {
            continue;
        }
        canonicals.insert(def.canonical);
        if !typed.contains(def.canonical) && !knobs.contains(def.canonical) {
            untyped.push(def.canonical);
        }
    }
    assert!(
        untyped.is_empty(),
        "compiler-affecting canonicals missing from FlexConfig::TYPED_CANONICALS: {untyped:?}"
    );
    // Reverse direction: everything typed is a real table
    // canonical or a documented alias, so the roster cannot
    // drift into fiction either.
    let fictional: Vec<&str> = typed
        .iter()
        .copied()
        .filter(|canonical| {
            !canonicals.contains(canonical)
                && !TABLE_ALIASES.contains(canonical)
                && !knobs.contains(canonical)
        })
        .collect();
    assert!(
        fictional.is_empty(),
        "TYPED_CANONICALS entries absent from the OptionDef table: {fictional:?}"
    );
}
