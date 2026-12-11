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
    /// Offending source line.
    pub excerpt: String,
}

impl CheckDiagnostic {
    /// `{path}({line}): col: {col} Error: {body}` + excerpt/caret block.
    #[must_use]
    pub fn to_reference_line(&self) -> String {
        let width = usize::try_from(self.col.saturating_sub(1)).unwrap_or(0);
        let caret = format!("{:>width$}^", "", width = width);
        format!(
            "{}({}): col: {} Error: {}\n\n{}\n{}",
            self.path, self.line, self.col, self.body, self.excerpt, caret
        )
    }
}

use crate::ast::Program;

/// Check sibling `.as` sources: `files` is `(path, text)` in a stable order.
/// Parse failures are skipped (the driver reports those itself).
#[must_use]
pub fn check_sources(files: &[(&str, &str)]) -> Vec<CheckDiagnostic> {
    let mut parsed: Vec<(&str, &str, Option<Program>)> = Vec::new();
    for (path, text) in files {
        let program = crate::parser::parse(text).ok();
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
    for (index, (path, text, program)) in parsed.iter().enumerate() {
        let Some(program) = program else {
            continue;
        };
        let mut file_checks = checks::FileChecks::new(&tables, index, path, text);
        file_checks.check_program(program, &mut out);
    }
    out.sort_by_key(|a| (a.path.clone(), a.line, a.col));
    out
}

mod checks;
mod meta;
mod tables;
mod walk;
mod walk_call;
