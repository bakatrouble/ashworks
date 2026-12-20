//! Extra semantic checks (C2 rejections): argument counts, bad metadata,
//! private/protected access, override mismatches, unimplemented interface
//! methods, duplicate definitions.
//!
//! Java: `ConstantEvaluator` (arity → `Incorrect number of arguments`,
//! access → `Attempted access of inaccessible property`), `FlowAnalyzer`
//! (override → `Method marked override…` / `Incompatible override` /
//! `Cannot redefine a final method`, interface → `Interface method … not
//! implemented`), `MetaDataEvaluator` (`Invalid metadata`). Runs over the
//! target's sibling `.as` sources with the real parser; anything unknown
//! (playerglobal bases, off-path types, dynamic receivers) stays silent.

/// One reference-shaped diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    /// Absolute source path (the harness masks the workdir).
    pub path: String,
    /// 1-based line and column.
    pub line: u32,
    /// 1-based column.
    pub col: u32,
    /// Reference body (no `Error:` prefix).
    pub body: String,
    /// Offending source line (empty for file-level errors).
    pub excerpt: String,
    /// Rendering shape (see [`DiagKind`]).
    pub kind: DiagKind,
}

/// Diagnostic rendering shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagKind {
    /// `{path}({line}): col: {col} Error: {body}` + excerpt/caret.
    Error,
    /// `{path}: Error: {body}` (circular inheritance; no position).
    FileError,
    /// `{path}({line}): col: {col} Warning: {body}` (`LintEvaluator`).
    LintWarning,
    /// `{path}({line}): col: {col}: Warning: {body}` (flex2 warnings).
    ColonWarning,
}

impl CheckDiagnostic {
    /// Reference-shaped block (no trailing blank line).
    #[must_use]
    pub fn to_reference_line(&self) -> String {
        match self.kind {
            DiagKind::FileError => format!("{}: Error: {}\n", self.path, self.body),
            DiagKind::Error | DiagKind::LintWarning | DiagKind::ColonWarning => {
                let width = usize::try_from(self.col.saturating_sub(1)).unwrap_or(0);
                let caret = format!("{:>width$}^", "", width = width);
                let (level, colon) = match self.kind {
                    DiagKind::Error => ("Error", false),
                    DiagKind::LintWarning => ("Warning", false),
                    _ => ("Warning", true),
                };
                format!(
                    "{}({}): col: {}{} {}: {}\n\n{}\n{}",
                    self.path,
                    self.line,
                    self.col,
                    if colon { ":" } else { "" },
                    level,
                    self.body,
                    self.excerpt,
                    caret
                )
            }
        }
    }
}

use ash_asc_parser::ast::Program;

/// Check sibling `.as` sources: `files` is `(path, text)` in a stable order.
/// Parse failures are skipped (the driver reports those itself).
/// `strict` is `compiler.strict` (`useStaticSemantics()`): off-strict,
/// arity and implicit-coercion errors are suppressed
/// (`ConstantEvaluator.java:2182-2197` under the static-semantics gate).
#[must_use]
pub fn check_sources(files: &[(&str, &str)], strict: bool) -> Vec<CheckDiagnostic> {
    check_sources_both(files, strict).0
}

/// [`check_sources`] plus the `LintEvaluator` warnings channel.
#[must_use]
pub fn check_sources_both(
    files: &[(&str, &str)],
    strict: bool,
) -> (Vec<CheckDiagnostic>, Vec<CheckDiagnostic>) {
    let mut parsed: Vec<(&str, &str, Option<Program>)> = Vec::new();
    for (path, text) in files {
        let program = ash_asc_parser::parser::parse(text).ok();
        parsed.push((path, text, program));
    }
    let mut tables = tables::Tables::default();
    for (index, (_, _, program)) in parsed.iter().enumerate() {
        let Some(program) = program else {
            continue;
        };
        tables.collect(index, program);
    }
    let mut out = Vec::new();
    let mut warns = Vec::new();
    for (index, (path, text, program)) in parsed.iter().enumerate() {
        let Some(program) = program else {
            continue;
        };
        let mut file_checks = checks::FileChecks::new(&tables, index, path, text, strict);
        file_checks.check_program(program, &mut out, &mut warns);
    }
    out.sort_by_key(|a| (a.path.clone(), a.line, a.col));
    warns.sort_by_key(|a| (a.path.clone(), a.line, a.col));
    (out, warns)
}

mod arg_coerce;
mod builtin_call;
mod checks;
mod inheritance;
mod meta;
mod override_checks;
mod tables;
mod walk;
mod walk_call;
