//! File-spec rules: the externally-visible-definition census and the
//! file-stem match.
//!
//! Java map: the `SourcePath`/`SourceList` single-public-definition check
//! (`modules/compiler/src/java/flex2/compiler/...`). Runs after a clean
//! parse, so syntax-broken files keep their syntax diagnostics; reported
//! file-wide without a line. Only on-disk sources carry a file name to
//! compare.
//!
//! Census (measured against the binary SDK): every definition declared
//! inside a package block counts — classes, interfaces, functions,
//! namespace definitions, and each `var`/`const` binding. Definitions
//! outside any package block are file-private and never count. Zero
//! visible definitions and more than one are both errors; exactly one
//! must bear the file stem's name.

use super::super::embed;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{CompileError, ReportedCode, Source};

/// The externally-visible-definition census plus the file-stem match
/// (`A file found in a source-path 'X' must have the same name as the
/// class definition inside the file 'Y'`). Skips inline sources and
/// stem-less paths.
pub(crate) fn check_class_filename(
    source: &Source,
    program: &ash_asc_parser::ast::Program,
) -> Result<(), CompileError> {
    fn push_visible<'a>(
        visible: &mut Vec<&'a str>,
        display: &mut Vec<String>,
        package: &str,
        name: &'a str,
    ) {
        if !visible.contains(&name) {
            visible.push(name);
            // `MoreThanOneDefinition` prints the top-level QNames:
            // `pkg:name` inside a named package, bare name at root.
            display.push(if package.is_empty() {
                name.to_string()
            } else {
                format!("{package}:{name}")
            });
        }
    }
    let Some(path) = source.file_path.as_deref() else {
        return Ok(());
    };
    let stem = path
        .file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    if stem.is_empty() {
        return Ok(());
    }
    // Distinct names in source order: same-name definition pairs are
    // the semantic duplicate-definition diagnostics' territory, not
    // the census's (the reference reports those, positioned, instead).
    let mut visible: Vec<&str> = Vec::new();
    let mut visible_display: Vec<String> = Vec::new();
    let mut total_defs: usize = 0;
    for pkg in &program.packages {
        let package = pkg.name.as_deref().unwrap_or_default();
        for item in &pkg.items {
            let ash_asc_parser::ast::PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.as_ref().kind {
                ash_asc_parser::ast::StmtKind::Class(decl) => {
                    total_defs += 1;
                    push_visible(&mut visible, &mut visible_display, package, &decl.name);
                }
                ash_asc_parser::ast::StmtKind::Interface(decl) => {
                    total_defs += 1;
                    push_visible(&mut visible, &mut visible_display, package, &decl.name);
                }
                ash_asc_parser::ast::StmtKind::Function(def) => {
                    if let Some(name) = &def.name {
                        total_defs += 1;
                        push_visible(&mut visible, &mut visible_display, package, name);
                    }
                }
                ash_asc_parser::ast::StmtKind::NamespaceDef { name, .. } => {
                    total_defs += 1;
                    push_visible(&mut visible, &mut visible_display, package, name);
                }
                ash_asc_parser::ast::StmtKind::Var(def) => {
                    for binding in &def.bindings {
                        total_defs += 1;
                        push_visible(&mut visible, &mut visible_display, package, &binding.name);
                    }
                }
                _ => {}
            }
        }
    }
    let display = embed::display_path(source);
    let fail = |message: String| {
        let (body, records) = join_blocks(&[
            DiagnosticBlock::file_error(&display, message).with_code(ReportedCode::Validation)
        ]);
        CompileError::ReportedDiagnostics {
            source: source.name.clone(),
            body,
            errors: 1,
            records,
        }
    };
    // Any duplicated name defers the whole file-spec check to the
    // semantic duplicate-definition diagnostics (they win over both
    // the census and the stem match in the reference).
    if total_defs > visible.len() {
        return Ok(());
    }
    match visible.len() {
        0 => Err(fail(
            "A file found in a source-path must have an externally visible definition. \
             If a definition in the file is meant to be externally visible, please put \
             the definition in a package."
                .to_string(),
        )),
        1 if stem == visible[0] => Ok(()),
        1 => Err(fail(format!(
            "A file found in a source-path '{stem}' must have the same name as the class \
             definition inside the file '{}'.",
            visible[0]
        ))),
        _ => Err(fail(format!(
            "A file found in a source-path can not have more than one externally visible \
             definition. {}",
            visible_display.join(";")
        ))),
    }
}
