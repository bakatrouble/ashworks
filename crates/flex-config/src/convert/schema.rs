//! Canonical-variable -> `flex.toml` destination/shape table for the
//! flat-TOML <-> `flex.toml` conversion (see `super`).
//!
//! This is *not* a second field-definition table: which flat
//! spellings exist, which spellings alias one canonical variable,
//! which variables are infinite lists, and the generated-key order
//! all come from the single `#[flex(...)]` definitions via
//! [`FieldMeta`] slices the caller passes in. The table here names
//! only what the definitions cannot know: the `flex.toml` section/
//! key each canonical variable lands on and the value shape that
//! key takes in the project schema (`mxmlc-cli`'s `COMPILER_KEYS`
//! in `cli/project/schema.rs`, mirrored by `CompilerOptions` in
//! `cli/project/types.rs`). The typed mismatches from
//! `docs/workflow/config-crate.md`'s slice-3 map live here as
//! shapes: `swf-version`/`default-frame-rate` (flat string <->
//! project integer), `default-background-color` (flat hex/dec
//! string <-> project `u32`), `default-size`/
//! `default-script-limits` (flat string tokens <-> project int
//! pair), `defines` (project key rename), `frames.frame` (flat
//! comma strings <-> project tables), and `jobs` (flat string <->
//! project int-or-string).

use crate::group::FieldMeta;

/// Value shape of one covered variable, in both document forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// TOML bool both ways (`compiler.debug` and friends).
    Bool,
    /// TOML string both ways (`target-player`).
    Str,
    /// Array of strings both ways (path/locale/class lists).
    StrList,
    /// Array of `a,b` strings both ways (`compiler.define` ->
    /// `defines`, `compiler.namespaces.namespace` -> `namespace`):
    /// exactly one comma, both sides non-empty, no further commas.
    Pairs,
    /// Array of `swc,url[,failover]` strings both ways
    /// (`runtime-shared-library-path`): at least two non-empty
    /// comma-separated parts.
    RslList,
    /// Flat string (Java `Integer.decode` forms) <-> project
    /// unsigned integer (`swf-version`, `default-background-color`).
    UInt,
    /// Flat string (Java `Integer.decode` forms) <-> project
    /// signed integer (`default-frame-rate`).
    Int,
    /// Flat 1-2 string tokens (comma-split) <-> project `[i64, i64]`
    /// (`default-size`, `default-script-limits`).
    Pair,
    /// Flat string <-> project integer-or-string (`jobs`).
    Jobs,
    /// Flat `label,classname...` strings <-> project
    /// `{ label, classes }` tables (`frames.frame` -> `frames`).
    Frames,
}

impl Shape {
    /// List-shaped variables concatenate across alias spellings and
    /// across the `[compiler]`/target layers; scalars replace.
    pub(super) fn is_list(self) -> bool {
        matches!(
            self,
            Shape::StrList | Shape::Pairs | Shape::RslList | Shape::Frames
        )
    }
}

/// One covered canonical variable and its `flex.toml` destination.
pub(super) struct Row {
    /// Java configuration-variable name (the `FieldMeta.canonical`
    /// values the row covers).
    pub(super) canonical: &'static str,
    /// Key inside `[compiler]` (project schema spelling).
    pub(super) key: &'static str,
    /// Value shape in both forms.
    pub(super) shape: Shape,
    /// Pair hint for `Shape::Pair` error messages (schema wording).
    pub(super) pair_hint: &'static str,
}

const fn row(canonical: &'static str, key: &'static str, shape: Shape) -> Row {
    Row {
        canonical,
        key,
        shape,
        pair_hint: "",
    }
}

const fn pair(canonical: &'static str, key: &'static str, hint: &'static str) -> Row {
    Row {
        canonical,
        key,
        shape: Shape::Pair,
        pair_hint: hint,
    }
}

/// Covered `[compiler]` variables (the 33 `COMPILER_KEYS` of the
/// project schema), keyed by canonical variable name.
pub(super) const ROWS: &[Row] = &[
    row("target-player", "target-player", Shape::Str),
    row("swf-version", "swf-version", Shape::UInt),
    row("load-config", "load-config", Shape::StrList),
    row("compiler.source-path", "source-path", Shape::StrList),
    row("compiler.locale", "locale", Shape::StrList),
    row("compiler.theme", "theme", Shape::StrList),
    row("compiler.namespaces.namespace", "namespace", Shape::Pairs),
    row("compiler.library-path", "library-path", Shape::StrList),
    row(
        "compiler.external-library-path",
        "external-library-path",
        Shape::StrList,
    ),
    row(
        "compiler.include-libraries",
        "include-libraries",
        Shape::StrList,
    ),
    row("compiler.define", "defines", Shape::Pairs),
    row(
        "compiler.keep-as3-metadata",
        "keep-as3-metadata",
        Shape::StrList,
    ),
    row("compiler.debug", "debug", Shape::Bool),
    row("compiler.optimize", "optimize", Shape::Bool),
    row("compiler.strict", "strict", Shape::Bool),
    row("compiler.accessible", "accessible", Shape::Bool),
    row(
        "compiler.show-actionscript-warnings",
        "show-actionscript-warnings",
        Shape::Bool,
    ),
    row(
        "compiler.show-binding-warnings",
        "show-binding-warnings",
        Shape::Bool,
    ),
    row(
        "compiler.show-deprecation-warnings",
        "show-deprecation-warnings",
        Shape::Bool,
    ),
    row(
        "compiler.keep-generated-actionscript",
        "keep-generated-actionscript",
        Shape::Bool,
    ),
    row("warnings", "warnings", Shape::Bool),
    row("use-network", "use-network", Shape::Bool),
    row(
        "static-link-runtime-shared-libraries",
        "static-link-runtime-shared-libraries",
        Shape::Bool,
    ),
    pair("default-size", "default-size", "[width, height]"),
    pair(
        "default-script-limits",
        "default-script-limits",
        "[max-recursion-depth, max-execution-time]",
    ),
    row(
        "default-background-color",
        "default-background-color",
        Shape::UInt,
    ),
    row("default-frame-rate", "default-frame-rate", Shape::Int),
    row(
        "runtime-shared-library-path",
        "runtime-shared-library-path",
        Shape::RslList,
    ),
    row(
        "runtime-shared-libraries",
        "runtime-shared-libraries",
        Shape::StrList,
    ),
    row("externs", "externs", Shape::StrList),
    row("includes", "includes", Shape::StrList),
    row("frames.frame", "frames", Shape::Frames),
    row("jobs", "jobs", Shape::Jobs),
];

/// The covered row for a canonical variable, when one exists.
pub(super) fn row_for_canonical(canonical: &str) -> Option<&'static Row> {
    ROWS.iter()
        .find(|candidate| candidate.canonical == canonical)
}

/// The covered row for a `[compiler]` key, when one exists.
pub(super) fn row_for_key(key: &str) -> Option<&'static Row> {
    ROWS.iter().find(|candidate| candidate.key == key)
}

/// Preferred flat key for a covered canonical variable: among the
/// caller's metadata for that variable, the spelling the project
/// translation itself emits (`argv.rs` in `mxmlc-cli`): the key
/// equal to the project key first (`debug`, `source-path`, ...),
/// then the `compiler.`-dotted spelling (`compiler.library-path`,
/// `compiler.include-libraries`, ...), then the first registered
/// spelling in metadata order (`compiler.define` before `define`,
/// `frames.frame`). Falls back to the canonical name when the
/// caller registered no spelling (the canonical name is itself a
/// flat key for the dotted variables).
pub(super) fn preferred_flat_key(row: &Row, meta: &[FieldMeta]) -> String {
    let dotted = format!("compiler.{}", row.key);
    let mut best: Option<(u8, usize, &str)> = None;
    for (index, entry) in meta.iter().enumerate() {
        if entry.canonical != row.canonical || entry.skip {
            continue;
        }
        let rank = if entry.toml == row.key {
            0
        } else if entry.toml == dotted {
            1
        } else {
            2
        };
        let candidate = (rank, index, entry.toml);
        if best.is_none_or(|current| candidate.0 < current.0) {
            best = Some(candidate);
        }
    }
    match best {
        Some((_, _, toml)) => toml.to_string(),
        None => row.canonical.to_string(),
    }
}
