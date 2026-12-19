//! Flat-TOML <-> `flex.toml` conversion (FLEX-162): the library
//! machinery between the generated `#[flex(...)]` definitions'
//! flat serde surface and the `flex.toml` project form. The flat
//! form is the derive-generated serde keys of the consumer groups
//! (`toml` names mirroring the CLI flags, dotted spellings quoted:
//! `"compiler.library-path"`); the project form is the grouped
//! schema of `mxmlc-cli`'s `cli/project/types.rs` (`[project]`,
//! `[compiler]`, `[[target]]`). See `docs/workflow/config-crate.md`,
//! "Slice 3b" for the field map.
//!
//! The conversion is value-level and metadata-driven: the caller
//! passes the definitions' [`FieldMeta`](crate::group::FieldMeta)
//! slice (e.g. `flex_compiler::mxmlc::cli::config_args::all_metadata()`), and
//! alias spellings, list-ness, and preferred flat keys are read
//! from it; only the project destinations/shapes live in
//! [`schema`]. No variable is keyed to a fixture or case.
//!
//! Conventions mirror the XML -> `flex.toml` converter
//! (`mxmlc-cli`'s `cli/project/convert_xml`):
//!
//! - Unsupported/unrepresentable variables are warned and omitted,
//!   never silently dropped: warning lines read `Warning:
//!   unsupported configuration variable '{var}' is not
//!   representable in {flex.toml|flat TOML} and was omitted` (the
//!   converter's `values.rs::warn` shape, minus its
//!   `{path}({line}):` prefix, which a value-level API cannot
//!   supply). Conversion still succeeds.
//! - Malformed values of covered variables are hard errors named
//!   by canonical variable, in the converter's shapes:
//!   `configuration variable '{var}' requires 'true' or 'false',
//!   got '{raw}'` (`values.rs::parse_bool`), `... requires an
//!   integer, got '{raw}'` (`values.rs::int_value`), and the
//!   frame/pair wordings of `convert_xml`/`schema` validation.
//! - Alias spellings of one canonical variable resolve exactly as
//!   the groups' resolved accessors do (`Compiler::debug_value`
//!   and peers: prefix-less spelling wins for scalars, both
//!   spellings concatenate for lists, `locale` short spelling wins
//!   outright via `split_multi`); a conflicting scalar alias is a
//!   lossy warning, equal aliases dedupe silently.

mod flat;
mod project;
mod schema;
mod values;

use crate::group::FieldMeta;

/// One conversion failure (message only; a CLI caller prefixes the
/// source path/line, as the XML converter's `ConvertError` does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionError {
    message: String,
}

impl ConversionError {
    fn new(message: String) -> Self {
        Self { message }
    }

    /// The full diagnostic body (`configuration variable ...`).
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for ConversionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConversionError {}

/// A converted document plus its warning lines (full text, no
/// trailing newline, mirroring the converter's warning records).
#[derive(Debug, Clone, PartialEq)]
pub struct ConvertedDocument {
    /// The converted TOML document (`toml::Value::Table`).
    pub value: toml::Value,
    /// Warn-and-omit records, in deterministic (sorted-key) order.
    pub warnings: Vec<String>,
}

/// Convert a flat-TOML document (the derive serde shape: keys are
/// the fields' `toml` names, e.g. `"compiler.library-path"`) to a
/// `flex.toml` project document (`[project]`/`[compiler]`/
/// `[[target]]`). `meta` is the definitions' generated metadata.
/// Covered variables convert per `schema`; every other set
/// variable warns and is omitted; malformed covered values are
/// hard errors. A single `file-spec` entry plus `output` attach
/// to one emitted `[[target]]` (the XML converter's rule).
pub fn flat_to_project(
    flat: &toml::Value,
    meta: &[FieldMeta],
) -> Result<ConvertedDocument, ConversionError> {
    flat::convert(flat, meta)
}

/// Convert a `flex.toml` project document to a flat-TOML document
/// (the derive serde shape). `[compiler]` lands on the preferred
/// flat spelling per variable; one `[[target]]` folds its
/// `compiler` table over `[compiler]` (lists concatenate, scalars
/// replace, mirroring `cli/project/resolve.rs`) and contributes
/// `file-spec`/`output`; `name`/`kind`/extra targets and unknown
/// keys warn and are omitted; malformed covered values are hard
/// errors.
pub fn project_to_flat(
    project: &toml::Value,
    meta: &[FieldMeta],
) -> Result<ConvertedDocument, ConversionError> {
    project::convert(project, meta)
}

/// Java `Integer.decode` (the converter's `values.rs::decode_int`
/// twin): optional sign, then `0x`/`#` hex, leading-`0` octal, or
/// decimal.
pub(super) fn decode_int(raw: &str) -> Option<i128> {
    let s = raw.trim();
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (radix, digits) =
        if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, r)
        } else if let Some(r) = rest.strip_prefix('#') {
            (16, r)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (8, &rest[1..])
        } else {
            (10, rest)
        };
    if digits.is_empty() {
        return None;
    }
    i128::from_str_radix(digits, radix)
        .ok()
        .map(|v| if negative { -v } else { v })
}

/// Display form of a TOML value for `got '{raw}'` diagnostics:
/// strings verbatim, everything else in TOML spelling.
pub(super) fn raw_of(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Whether a flat value counts as set for warn-on-uncovered
/// purposes: flat serde always emits flag bools and empty lists,
/// so `false`/empty carry no setting and never warn.
pub(super) fn is_set(value: &toml::Value) -> bool {
    match value {
        toml::Value::Boolean(flag) => *flag,
        toml::Value::Array(items) => !items.is_empty(),
        _ => true,
    }
}

/// The converter's unsupported-variable warning (`values.rs::warn`),
/// destination-named per direction.
pub(super) fn unsupported(var: &str, into: &str) -> String {
    format!(
        "Warning: unsupported configuration variable '{var}' is not representable in {into} \
         and was omitted"
    )
}

pub(super) fn err(message: String) -> ConversionError {
    ConversionError::new(message)
}

pub(super) fn requires_bool(var: &str, raw: &str) -> ConversionError {
    err(format!(
        "configuration variable '{var}' requires 'true' or 'false', got '{raw}'"
    ))
}

pub(super) fn requires_int(var: &str, raw: &str) -> ConversionError {
    err(format!(
        "configuration variable '{var}' requires an integer, got '{raw}'"
    ))
}
