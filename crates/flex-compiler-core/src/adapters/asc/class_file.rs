//! File-spec rule: the file stem must match the class defined inside.
//!
//! Java map: the `SourcePath`/`SourceList` single-public-definition check
//! (`modules/compiler/src/java/flex2/compiler/...`). Runs after a clean
//! parse, so syntax-broken files keep their syntax diagnostics; reported
//! file-wide without a line. Only on-disk sources carry a file name to
//! compare.

use super::super::embed;
use crate::{CompileError, Source};

/// The file stem must match the class defined inside (`A file found in a
/// source-path 'X' must have the same name as the class definition inside
/// the file 'Y'`). Skips inline sources, stem-less paths, class-less
/// programs, and exact matches.
pub(crate) fn check_class_filename(
    source: &Source,
    program: &asc_frontend::ast::Program,
) -> Result<(), CompileError> {
    let Some(path) = source.file_path.as_deref() else {
        return Ok(());
    };
    let stem = path
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    if stem.is_empty() {
        return Ok(());
    }
    let mut class: Option<&str> = None;
    for pkg in &program.packages {
        for item in &pkg.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                if let asc_frontend::ast::Stmt::Class(decl) = stmt.as_ref() {
                    class = Some(&decl.name);
                    break;
                }
            }
        }
        if class.is_some() {
            break;
        }
    }
    if class.is_none() {
        for stmt in &program.statements {
            if let asc_frontend::ast::Stmt::Class(decl) = stmt {
                class = Some(&decl.name);
                break;
            }
        }
    }
    let Some(class) = class else {
        return Ok(());
    };
    if stem == class {
        return Ok(());
    }
    let display = embed::display_path(source);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: format!(
            "{display}: Error: A file found in a source-path '{stem}' must have the same name as the class definition inside the file '{class}'.\n"
        ),
        errors: 1,
    })
}
