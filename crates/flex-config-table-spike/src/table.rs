//! Prototype table rows, transcribed field-for-field from the
//! current derive definitions:
//!
//! * compc `Toggles` — `crates/flex-compiler/src/compc/config_args/toggles.rs`
//! * compc `Invocation::load_config` (list proof; the `+=`
//!   append-spelling vehicle) — `.../compc/config_args/invocation.rs`
//! * shared `Diagnostics` / `OutputFile` / `InvocationTokens` —
//!   `crates/flex-config/src/defs/{diagnostics,output,tokens}.rs`
//!
//! Help texts are shortened to one line; the design being proven
//! does not depend on verbatim help (the current derive emits
//! rustdoc verbatim and the inventory counts it as a column).
//!
//! One deliberate correction versus the derive defaults: compc's
//! `strict` row states `canonical = "compiler.strict"` here. In
//! the current definitions the field has no `canonical` key, so
//! the derive defaults it to the compat spelling `"strict"`
//! (`model.rs:358`) — a gap the design doc calls out. The
//! prototype table states canonical names explicitly.

use crate::def::{Arity, Merge, OptionDef, ValueKind};

const fn tri_bool(
    id: &'static str,
    canonical: &'static str,
    compat: &'static str,
    aliases: &'static [&'static str],
    modern: &'static str,
    group: &'static str,
    help: &'static str,
) -> OptionDef {
    OptionDef {
        id,
        canonical,
        compat,
        aliases,
        short: None,
        modern: Some(modern),
        group,
        kind: ValueKind::TriBool,
        arity: Arity::OptionalEquals,
        value_names: &["bool"],
        default_missing: None,
        possible: &[],
        toml: compat,
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceWhenSet,
        skip: false,
        help,
    }
}

const fn single_string(
    id: &'static str,
    canonical: &'static str,
    compat: &'static str,
    short: Option<char>,
    group: &'static str,
    value_names: &'static [&'static str],
    help: &'static str,
) -> OptionDef {
    OptionDef {
        id,
        canonical,
        compat,
        aliases: &[],
        short,
        modern: Some(compat),
        group,
        kind: ValueKind::SingleString,
        arity: Arity::Exact1,
        value_names,
        default_missing: None,
        possible: &[],
        toml: compat,
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help,
    }
}

const fn optional_string(
    id: &'static str,
    canonical: &'static str,
    compat: &'static str,
    group: &'static str,
    help: &'static str,
) -> OptionDef {
    OptionDef {
        id,
        canonical,
        compat,
        aliases: &[],
        short: None,
        modern: Some(compat),
        group,
        kind: ValueKind::OptionalString,
        arity: Arity::OptionalSpace,
        value_names: &["bool"],
        default_missing: None,
        possible: &[],
        toml: compat,
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help,
    }
}

/// The prototype rows (compc surface + shared groups).
pub static PROTOTYPE_TABLE: &[OptionDef] = &[
    // --- compc Toggles (crates/flex-compiler/src/compc/config_args/toggles.rs) ---
    tri_bool(
        "compute_digest",
        "compute-digest",
        "compute-digest",
        &[],
        "compute-digest",
        "toggles",
        "Compute catalog digests (Java -compute-digest, default on).",
    ),
    tri_bool(
        "debug",
        "compiler.debug",
        "debug",
        &["compiler.debug"],
        "debug",
        "toggles",
        "Debug SWCs (Java -compiler.debug).",
    ),
    tri_bool(
        "omit_trace_statements",
        "compiler.omit-trace-statements",
        "omit-trace-statements",
        &["compiler.omit-trace-statements"],
        "omit-trace-statements",
        "toggles",
        "Omit trace statements (default true).",
    ),
    OptionDef {
        id: "jobs",
        canonical: "jobs",
        compat: "jobs",
        aliases: &[],
        short: Some('j'),
        modern: Some("jobs"),
        group: "toggles",
        kind: ValueKind::OptionalAutoString,
        arity: Arity::OptionalEquals,
        value_names: &["n"],
        default_missing: Some("auto"),
        possible: &[],
        toml: "jobs",
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help: "Parallel worker count (port-only -jobs[=<n>], -j[=<n>]).",
    },
    optional_string(
        "benchmark",
        "benchmark",
        "benchmark",
        "toggles",
        "Benchmark timings (Java -benchmark).",
    ),
    single_string(
        "benchmark_compiler_details",
        "benchmark-compiler-details",
        "benchmark-compiler-details",
        None,
        "toggles",
        &["int"],
        "Compiler-detail benchmark level (default 0).",
    ),
    optional_string(
        "strict",
        "compiler.strict",
        "strict",
        "toggles",
        "Accepted, unused by the covered pipeline (Java -compiler.strict).",
    ),
    tri_bool(
        "allow_source_path_overlap",
        "compiler.allow-source-path-overlap",
        "compiler.allow-source-path-overlap",
        &[],
        "allow-source-path-overlap",
        "toggles",
        "Allow overlapping source-path entries.",
    ),
    optional_string(
        "verbose_stacktraces",
        "verbose-stacktraces",
        "verbose-stacktraces",
        "toggles",
        "Accepted, unused by the covered pipeline.",
    ),
    single_string(
        "incremental_cache_dir",
        "incremental-cache-dir",
        "incremental-cache-dir",
        None,
        "toggles",
        &["dir"],
        "Persistent per-unit cache directory (port-only).",
    ),
    tri_bool(
        "watch",
        "watch",
        "watch",
        &[],
        "watch",
        "toggles",
        "Watch mode (port-only --watch).",
    ),
    // --- compc Invocation::load_config (list proof) ---
    OptionDef {
        id: "load_config",
        canonical: "load-config",
        compat: "load-config",
        aliases: &[],
        short: None,
        modern: Some("load-config"),
        group: "invocation",
        kind: ValueKind::ListString,
        arity: Arity::OptionalSpace,
        value_names: &["filename"],
        default_missing: None,
        possible: &[],
        toml: "load-config",
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ConcatList,
        skip: false,
        help: "Config file over defaults (repeatable).",
    },
    // --- shared Diagnostics (flex-config::defs::diagnostics) ---
    OptionDef {
        id: "diagnostics_format",
        canonical: "diagnostics-format",
        compat: "diagnostics-format",
        aliases: &[],
        short: None,
        modern: Some("diagnostics-format"),
        group: "diagnostics",
        kind: ValueKind::SingleString,
        arity: Arity::Exact1,
        value_names: &["format"],
        default_missing: None,
        possible: &["text", "json", "sarif"],
        toml: "diagnostics-format",
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help: "Diagnostics format: text (default), json or sarif.",
    },
    // --- shared OutputFile (flex-config::defs::output) ---
    OptionDef {
        id: "output",
        canonical: "output",
        compat: "output",
        aliases: &[],
        short: Some('o'),
        modern: Some("output"),
        group: "output",
        kind: ValueKind::SingleString,
        arity: Arity::Exact1,
        value_names: &["filename"],
        default_missing: None,
        possible: &[],
        toml: "output",
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help: "Output file (Java -output).",
    },
    // --- shared InvocationTokens (flex-config::defs::tokens) ---
    OptionDef {
        id: "flexlib",
        canonical: "flexlib",
        compat: "flexlib",
        aliases: &[],
        short: None,
        modern: Some("flexlib"),
        group: "tokens",
        kind: ValueKind::SingleString,
        arity: Arity::Exact1,
        value_names: &["path"],
        default_missing: None,
        possible: &[],
        toml: "flexlib",
        env: Some("FLEX_HOME"),
        env_suffix: "/frameworks",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help: "Flex framework directory (env: $FLEX_HOME/frameworks).",
    },
    OptionDef {
        id: "configname",
        canonical: "configname",
        compat: "configname",
        aliases: &[],
        short: None,
        modern: Some("configname"),
        group: "tokens",
        kind: ValueKind::SingleString,
        arity: Arity::Exact1,
        value_names: &["name"],
        default_missing: None,
        possible: &[],
        toml: "configname",
        env: None,
        env_suffix: "",
        list: false,
        merge: Merge::ReplaceScalar,
        skip: false,
        help: "Config name (default flex) for the default config path.",
    },
];

/// The row for one option id, when the table has one.
pub fn row(id: &str) -> Option<&'static OptionDef> {
    PROTOTYPE_TABLE.iter().find(|d| d.id == id)
}
