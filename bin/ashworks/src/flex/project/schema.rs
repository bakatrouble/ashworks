//! `ashworks.toml` parsing for the modern CLI: unknown-key and
//! type-error reporting with byte spans, plus structural
//! validation. The field types live in `types`; resolution into
//! targets lives in `resolve`. Errors carry the offending byte
//! span (and its 1-based line/column) so `ashworks` can render them
//! in its own diagnostic shape (`path(line:col): error: …`).

use std::ops::Range;

use super::types::ProjectFile;
use super::validate::validate_file;

/// Compiler-option keys shared by `[compiler]` and each target's
/// `compiler` table (kept in sync with [`CompilerOptions`] renames:
/// the pipeline schema keys plus the flex-only `rsl-domain`,
/// `include-resource-bundles`,
/// `include-inheritance-dependencies-only`, `benchmark`,
/// `resource-bundle-list`, `link-report`,
/// `diagnostics-format` and `diagnostics-output`).
pub(crate) const COMPILER_KEYS: &[&str] = &[
    "source-path",
    "library-path",
    "external-library-path",
    "locale",
    "theme",
    "namespace",
    "load-config",
    "include-libraries",
    "include-resource-bundles",
    "runtime-shared-library-path",
    "runtime-shared-libraries",
    "rsl-domain",
    "defines",
    "externs",
    "includes",
    "keep-as3-metadata",
    "frames",
    "target-player",
    "swf-version",
    "debug",
    "optimize",
    "strict",
    "accessible",
    "use-network",
    "warnings",
    "show-actionscript-warnings",
    "show-binding-warnings",
    "show-deprecation-warnings",
    "keep-generated-actionscript",
    "static-link-runtime-shared-libraries",
    "include-inheritance-dependencies-only",
    "benchmark",
    "resource-bundle-list",
    "default-size",
    "default-background-color",
    "default-frame-rate",
    "default-script-limits",
    "jobs",
    "link-report",
    "diagnostics-format",
    "diagnostics-output",
];

const PROJECT_KEYS: &[&str] = &["name", "flexlib", "configname"];
const TARGET_KEYS: &[&str] = &["name", "kind", "main", "output", "compiler"];
const FRAME_KEYS: &[&str] = &["label", "classes"];

/// A project-file error: `message` plus the byte `span` in the
/// source text when one is known (unknown-key, type and most
/// validation errors carry one), with the span's 1-based
/// `line`/`column` precomputed for rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError {
    /// Human-readable error body (no path prefix; the caller adds it).
    pub message: String,
    /// Byte range of the offending token/value in the source text.
    pub span: Option<Range<usize>>,
    /// 1-based line of `span`'s start, when known.
    pub line: Option<usize>,
    /// 1-based column (in chars) of `span`'s start, when known.
    pub column: Option<usize>,
}

impl ProjectError {
    fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span: None,
            line: None,
            column: None,
        }
    }

    fn at(text: &str, span: Range<usize>, message: impl Into<String>) -> Self {
        let (line, column) = line_col(text, span.start);
        Self {
            message: message.into(),
            span: Some(span),
            line: Some(line),
            column: Some(column),
        }
    }
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.line, self.column) {
            (Some(line), Some(column)) => write!(f, "{line}:{column}: {}", self.message),
            (Some(line), None) => write!(f, "{line}: {}", self.message),
            _ => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ProjectError {}

/// 1-based (line, column-in-chars) of byte offset `byte` in `text`.
fn line_col(text: &str, byte: usize) -> (usize, usize) {
    let upto = &text[..byte.min(text.len())];
    let line = upto.matches('\n').count() + 1;
    let column = upto
        .rsplit('\n')
        .next()
        .map_or(1, |tail| tail.chars().count() + 1);
    (line, column)
}

fn from_toml_error(text: &str, error: &toml::de::Error) -> ProjectError {
    match error.span() {
        Some(span) => ProjectError::at(text, span.start..span.end.min(text.len()), error.message()),
        None => ProjectError::plain(error.message()),
    }
}

/// Byte span of the key token in a `key = …` assignment naming
/// `key` in `text` (bare or quoted spelling). First pass: an
/// assignment starting a line (the common `[table]` layout);
/// second pass: the token anywhere a key can start (inline
/// tables). Used only to locate errors for reporting.
fn key_span(text: &str, key: &str) -> Option<Range<usize>> {
    let spellings = [key.to_string(), format!("\"{key}\""), format!("'{key}'")];
    let mut line_start = 0usize;
    for line in text.split_inclusive('\n') {
        let indent = line.len() - line.trim_start().len();
        let rest = &line[indent..];
        for spelling in &spellings {
            if let Some(after) = rest.strip_prefix(spelling.as_str())
                && after.trim_start().starts_with('=')
            {
                let start = line_start + indent;
                return Some(start..start + spelling.chars().map(char::len_utf8).sum::<usize>());
            }
        }
        line_start += line.len();
    }
    for spelling in &spellings {
        let mut from = 0usize;
        while let Some(pos) = text[from..].find(spelling.as_str()) {
            let start = from + pos;
            let before_ok = start == 0
                || text.as_bytes()[start - 1].is_ascii_whitespace()
                || matches!(text.as_bytes()[start - 1], b'{' | b'[' | b',');
            let after = &text[start + spelling.len()..];
            if before_ok && after.trim_start().starts_with('=') {
                return Some(start..start + spelling.len());
            }
            from = start + spelling.len();
        }
    }
    None
}

pub(super) fn err_at_key(text: &str, key: &str, message: impl Into<String>) -> ProjectError {
    match key_span(text, key) {
        Some(span) => ProjectError::at(text, span, message),
        None => ProjectError::plain(message),
    }
}

fn check_table_keys(
    text: &str,
    table: &toml::Table,
    allowed: &[&str],
    context: &str,
) -> Result<(), ProjectError> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(err_at_key(
                text,
                key,
                format!("unknown key '{key}' in {context}"),
            ));
        }
    }
    Ok(())
}

fn check_compiler_table(text: &str, table: &toml::Table) -> Result<(), ProjectError> {
    check_table_keys(text, table, COMPILER_KEYS, "[compiler]")?;
    if let Some(toml::Value::Array(frames)) = table.get("frames") {
        for frame in frames {
            if let Some(frame_table) = frame.as_table() {
                check_table_keys(text, frame_table, FRAME_KEYS, "frames entry")?;
            }
        }
    }
    Ok(())
}

/// Walk the generic TOML value and reject unknown keys at every
/// schema level (serde alone does not guarantee the key-specific
/// span through every nesting).
fn check_unknown_keys(text: &str, root: &toml::Value) -> Result<(), ProjectError> {
    let Some(table) = root.as_table() else {
        return Ok(());
    };
    check_table_keys(
        text,
        table,
        &["project", "compiler", "target"],
        "ashworks.toml",
    )?;
    if let Some(toml::Value::Table(project)) = table.get("project") {
        check_table_keys(text, project, PROJECT_KEYS, "[project]")?;
    }
    if let Some(toml::Value::Table(compiler)) = table.get("compiler") {
        check_compiler_table(text, compiler)?;
    }
    if let Some(toml::Value::Array(targets)) = table.get("target") {
        for target in targets {
            let Some(target_table) = target.as_table() else {
                continue;
            };
            check_table_keys(text, target_table, TARGET_KEYS, "[[target]]")?;
            if let Some(toml::Value::Table(compiler)) = target_table.get("compiler") {
                check_compiler_table(text, compiler)?;
            }
        }
    }
    Ok(())
}

/// Parse and validate an `ashworks.toml` document. Unknown keys name
/// the key and point at its token; TOML syntax/type errors carry
/// the parser's byte span; structural validation points at the
/// offending key when one can be located.
pub fn parse_project_str(text: &str) -> Result<ProjectFile, ProjectError> {
    let value: toml::Value = toml::from_str(text).map_err(|e| from_toml_error(text, &e))?;
    check_unknown_keys(text, &value)?;
    let file: ProjectFile = toml::from_str(text).map_err(|e| from_toml_error(text, &e))?;
    validate_file(text, &file)?;
    Ok(file)
}
