//! The option-table row type. Every field here exists because at
//! least one production `#[flex(...)]` attribute (or one behaviour
//! the derive+runtime pair exhibits today) needs it; see the
//! inventory in `docs/workflow/config-option-table.md` for the
//! per-key counts and example fields.

/// The Rust field shape a row accepts, mirroring the derive's
/// `Kind` classification (`crates/flex-config-derive/src/model.rs:35-48`)
/// plus the distinctions the legacy grammar itself forces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// `Option<bool>`: Java bool pattern. Bare flag = `true`,
    /// value only via `=` (`require_equals`), never a space token.
    TriBool,
    /// `Option<String>` with a required value (space or `=` form).
    SingleString,
    /// `Option<String>` with `num_args = "0..=1"` and no
    /// `require_equals` (compc's accepted-and-ignored toggles:
    /// bare, `=v`, or one space token). Bare = present, no value.
    OptionalString,
    /// `Option<String>` with `num_args = "0..=1"`,
    /// `require_equals`, and `default_missing` (`-jobs`: bare =
    /// the `default_missing` text, e.g. `"auto"`).
    OptionalAutoString,
    /// `Vec<String>`: repeatable occurrences, each carrying at
    /// most one value in the compc shape (`num_args = "0..=1"`).
    ListString,
}

/// Argument-count shape, kept separate from [`ValueKind`] because
/// the derive allows overriding arity per field (`num_args` key)
/// and the Java schema counts arguments independently of the CLI
/// occurrence shape (a 2-arg Java variable is one comma token on
/// the CLI — see the design doc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// Exactly one value per occurrence.
    Exact1,
    /// Zero or one value; a value requires `=`.
    OptionalEquals,
    /// Zero or one value; a space token is consumed when present.
    OptionalSpace,
    /// One or two values (the `Option<Vec<String>>` pair shape,
    /// e.g. `default-size`); not exercised by the prototype rows
    /// but part of the inventoried vocabulary.
    OneToTwo,
}

/// How a layer merges over a lower layer (`merge_over` in the
/// derive glue, `crates/flex-config-derive/src/glue_gen.rs:35-64`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    /// Scalars: upper layer replaces when set.
    ReplaceScalar,
    /// Bool flags: set in the upper layer replaces (tri-state;
    /// plain `bool` fields OR, a distinction the table keeps in
    /// the typed view rather than the buffer).
    ReplaceWhenSet,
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
    /// Stable option id (the Rust field name today, e.g.
    /// `"compiler_debug"`); the buffer key and the modern clap
    /// argument id.
    pub id: &'static str,
    /// Java configuration-variable name (`compiler.locale`, ...).
    /// Defaults to the compat spelling in the derive today; the
    /// prototype sets it explicitly where they differ (compc
    /// `debug` -> `compiler.debug`), which is one of the gaps the
    /// design doc calls out.
    pub canonical: &'static str,
    /// Primary legacy long spelling (the derive's `compat`).
    pub compat: &'static str,
    /// Further legacy long spellings (the derive's `gnu` when it
    /// differs from `compat`, plus `aliases`). Order matters only
    /// for help rendering.
    pub aliases: &'static [&'static str],
    /// Short spelling, if any (`-o`, `-j`).
    pub short: Option<char>,
    /// Modern (GNU) long spelling for the clap front end. ``None``
    /// means the option is legacy-only.
    pub modern: Option<&'static str>,
    /// Group name this row belongs to (composition/flattening).
    pub group: &'static str,
    /// Value shape and arity.
    pub kind: ValueKind,
    pub arity: Arity,
    /// Help value name(s) (`value_name` / `value_names`).
    pub value_names: &'static [&'static str],
    /// Bare-flag value for [`Arity::OptionalEquals`] string rows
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
    /// Layer-merge behaviour for list rows.
    pub merge: Merge,
    /// Invocation state only: no argv/TOML surface (the derive's
    /// `skip`). The legacy parser records it from raw argv scans,
    /// never from a flag token.
    pub skip: bool,
    /// Doc-comment help text (the derive reads rustdoc).
    pub help: &'static str,
}

impl OptionDef {
    /// Every long spelling the legacy parser accepts: compat
    /// first, then aliases. (The derive emits compat as the clap
    /// long and the rest as `.alias(...)`.)
    pub fn spellings(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.compat).chain(self.aliases.iter().copied())
    }

    /// The name Java-shaped error messages use for this variable
    /// on duplicate/missing/invalid errors. Today that is the
    /// clap long the derive emitted (compat), extracted from
    /// clap's rendered text by hand (`compc/args.rs`); the table
    /// makes it data instead of text scraping.
    pub fn report_name(&self) -> &'static str {
        self.compat
    }

    /// Whether a second occurrence (any spelling) is an error:
    /// every non-list kind in the prototype groups is single-set.
    /// List rows repeat freely.
    pub fn repeatable(&self) -> bool {
        self.kind == ValueKind::ListString
    }
}
