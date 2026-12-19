// SPDX-License-Identifier: LGPL-3.0-or-later
//! Runtime option-table row (FLEX-310 phase 0/1, productionised
//! from the `flex-config-table-spike` prototype design,
//! `docs/workflow/config-option-table.md` §4).
//!
//! The derive emits one [`OptionDef`] per `#[flex(...)]` field
//! (`FlexConfigGroup::option_defs`); the TOML/env/merge
//! interpreters in [`crate::option_loader`] and the generated
//! merge/env glue consume the same rows, so the surfaces cannot
//! drift. `FieldMeta` stays for its existing consumers until the
//! later migration phases retire it.

/// The Rust field shape a row accepts. Extends the prototype set
/// with the production kinds the inventory found (`bool` SetTrue
/// flags, `Option<PathBuf>` single paths, `Option<Vec<String>>`
/// pairs — `config-option-table.md` §1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// `bool`: SetTrue flag, no value.
    FlagBool,
    /// `Option<bool>`: Java bool pattern. Bare flag = `true`,
    /// value only via `=` (`require_equals`), never a space token.
    TriBool,
    /// `Option<String>` with a required value (space or `=` form).
    SingleString,
    /// `Option<PathBuf>` with a required value. Empty-`=`
    /// rejection differs per surface (mxmlc rejects, compc
    /// accepts as string) and stays a front-end rule (§3/§5).
    SinglePath,
    /// `Option<String>` with `num_args = "0..=1"` and no
    /// `require_equals` (compc's accepted-and-ignored toggles:
    /// bare, `=v`, or one space token). Bare = present, no value.
    OptionalString,
    /// `Option<String>` with `num_args = "0..=1"`,
    /// `require_equals`, and `default_missing` (`-jobs`: bare =
    /// the `default_missing` text, e.g. `"auto"`).
    OptionalAutoString,
    /// `Vec<String>`: repeatable occurrences.
    ListString,
    /// `Option<Vec<String>>`: one occurrence of 1..=2 values
    /// (`-default-size` width/height pair shape).
    PairString,
}

/// Argument-count shape, kept separate from [`ValueKind`] because
/// the derive allows overriding arity per field (`num_args` key)
/// and the Java schema counts arguments independently of the CLI
/// occurrence shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// Exactly one value per occurrence.
    Exact1,
    /// Zero or one value; a value requires `=`.
    OptionalEquals,
    /// Zero or one value; a space token is consumed when present.
    OptionalSpace,
    /// One or two values (the `Option<Vec<String>>` pair shape).
    OneToTwo,
    /// Zero or more values per occurrence (`num_args = "0.."`).
    ZeroOrMore,
    /// One or more values per occurrence (`num_args = "1.."`).
    OneOrMore,
}

/// How a layer merges over a lower layer (the derive glue's
/// merge rules, `glue_gen.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    /// Scalars: upper layer replaces when set.
    ReplaceScalar,
    /// `bool` flags: OR across layers (a layer can only turn a
    /// SetTrue flag on, never off).
    OrBool,
    /// Lists concatenate in layer order.
    ConcatList,
    /// Lists extend with deduplication (`compiler.keep-as3-metadata`).
    UnionList,
    /// Lists replace when the upper layer is non-empty
    /// (`compiler.locale`, FLEX-163).
    ReplaceListWhenNonEmpty,
}

/// One row of the option table: everything every front end needs
/// to know about one configuration variable.
#[derive(Debug, Clone, Copy)]
pub struct OptionDef {
    /// Stable option id (the Rust field name, e.g.
    /// `"compiler_debug"`); the buffer key and clap argument id.
    pub id: &'static str,
    /// Java configuration-variable name (`compiler.locale`, ...).
    pub canonical: &'static str,
    /// Primary legacy long spelling (the derive's `compat`).
    pub compat: &'static str,
    /// Further legacy long spellings (`gnu` when it differs from
    /// `compat`, plus `aliases`, in emission order).
    pub aliases: &'static [&'static str],
    /// Short spelling, if any (`-o`, `-j`).
    pub short: Option<char>,
    /// Modern (GNU) long spelling for a future clap front end;
    /// `None` until that migration phase (today the `gnu` alias
    /// doubles as the modern spelling where present).
    pub modern: Option<&'static str>,
    /// Owning group name (the derive struct name).
    pub group: &'static str,
    /// Value shape and arity.
    pub kind: ValueKind,
    pub arity: Arity,
    /// Help value name(s) (`value_name` / `value_names`).
    pub value_names: &'static [&'static str],
    /// Bare-flag value for optional-value string rows
    /// (`-jobs` -> `"auto"`); `None` for tri-state bools, whose
    /// bare value is `true` by kind.
    pub default_missing: Option<&'static str>,
    /// Allowed values (`possible`), when the row is an enum.
    pub possible: &'static [&'static str],
    /// Flat-TOML key (the derive's `toml`, defaulting to compat).
    pub toml: &'static str,
    /// Environment variable for the env layer, if any.
    pub env: Option<&'static str>,
    /// Text appended to the env value before assignment
    /// (`FLEX_HOME` -> `.../frameworks`).
    pub env_suffix: &'static str,
    /// Infinite-list variable in the Java schema (drives the
    /// `AmbiguousParse` pre-check in mxmlc).
    pub list: bool,
    /// Layer-merge behaviour for the row.
    pub merge: Merge,
    /// Invocation state only: no argv/TOML surface (the derive's
    /// `skip`).
    pub skip: bool,
    /// Doc-comment help text (the derive reads rustdoc).
    pub help: &'static str,
}

impl OptionDef {
    /// Every long spelling the legacy parser accepts: compat
    /// first, then aliases (mirrors the derive's clap emission:
    /// compat as `--long`, the rest as `.alias(...)`).
    pub fn spellings(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.compat).chain(self.aliases.iter().copied())
    }

    /// The name Java-shaped error messages use for this variable
    /// on duplicate/missing/invalid errors: the compat spelling
    /// (today extracted from clap's rendered text by hand in the
    /// compc driver; the table makes it data).
    #[must_use]
    pub const fn report_name(&self) -> &'static str {
        self.compat
    }

    /// Whether a second occurrence (any spelling) is allowed:
    /// list rows repeat freely; everything else is single-set.
    #[must_use]
    pub const fn repeatable(&self) -> bool {
        matches!(self.kind, ValueKind::ListString)
    }
}
