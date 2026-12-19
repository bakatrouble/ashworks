//! Typed AS2 compile entry point (FLEX-324 phase 4).
//!
//! Compiles ActionScript 2 scripts/classes to a standalone SWF
//! through the `flex-as2` frontend (Rascal-derived, see
//! `docs/workflow/as2-rascal-design.md`). This is deliberately
//! separate from the `mxmlc`/`compc` argv pipelines ([`crate::compile`]):
//! AS2 has no MXML/project pipeline to join. Errors surface as
//! this crate's structured [`Diagnostics`] (field-for-field
//! conversion from `flex_as2::Diagnostic`), with the rendered
//! AS2 text diagnosable verbatim in `stderr`.

use crate::compile::CompileOutput;
use crate::diagnostics::{Diagnostic, Diagnostics, Severity};
use std::path::PathBuf;

/// One typed AS2 compile request for [`compile_as2`].
#[derive(Debug, Clone, PartialEq)]
pub struct As2Project {
    /// Loose script files (`.as`), executed in order.
    pub scripts: Vec<PathBuf>,
    /// Dotted class names to compile (resolved under
    /// `source_path` roots, `some.ClassName` → `some/ClassName.as`).
    pub classes: Vec<String>,
    /// Classpath roots for class resolution.
    pub source_path: Vec<PathBuf>,
    /// Output SWF path. `None` derives from the first script
    /// (extension replaced with `.swf`).
    pub output: Option<PathBuf>,
    /// SWF version (default 15 = Flash Player 11.2 era).
    pub swf_version: u8,
    /// Frame rate (default 24).
    pub frame_rate: f32,
}

impl Default for As2Project {
    fn default() -> Self {
        Self {
            scripts: vec![],
            classes: vec![],
            source_path: vec![],
            output: None,
            swf_version: 15,
            frame_rate: 24.0,
        }
    }
}

impl From<&flex_as2::Diagnostic> for Diagnostic {
    fn from(diag: &flex_as2::Diagnostic) -> Self {
        Self {
            file: diag.file.clone(),
            line: diag.line,
            column: diag.column,
            severity: match diag.severity {
                flex_as2::Severity::Error => Severity::Error,
                flex_as2::Severity::Warning => Severity::Warning,
            },
            message: diag.message.clone(),
            code: diag.code.clone(),
            byte_span: diag.span.map(|s| (s.start, s.end)),
        }
    }
}

fn diagnostics_from(errors: &[flex_as2::Diagnostic], stderr: String) -> Diagnostics {
    let records: Vec<Diagnostic> = errors.iter().map(Diagnostic::from).collect();
    let exit_code = u8::try_from(
        records
            .iter()
            .filter(|r| r.severity == Severity::Error)
            .count()
            .min(u8::MAX as usize),
    )
    .unwrap_or(u8::MAX);
    Diagnostics::from_parts(records, exit_code, String::new(), stderr)
}

fn single_diagnostic(file: Option<String>, message: &str, code: &str) -> Diagnostics {
    diagnostics_from(
        &[flex_as2::Diagnostic {
            file,
            line: None,
            column: None,
            severity: flex_as2::Severity::Error,
            message: message.to_string(),
            code: Some(code.to_string()),
            span: None,
        }],
        format!("Error: {message}\n"),
    )
}

/// Compile an AS2 project to a standalone SWF.
///
/// Scripts execute in order; classes are loaded after scripts
/// (a single `static function main()` among them becomes the
/// entry point, matching the `flex-as2` program semantics).
/// On success the SWF bytes are returned in
/// [`CompileOutput::bytes`] and written to the output path
/// (explicit or derived from the first script).
///
/// # Errors
/// Returns [`Diagnostics`] with one converted record per
/// `flex-as2` diagnostic (parse, resolve, codegen, SWF emission,
/// or output-write failures).
pub fn compile_as2(project: &As2Project) -> Result<CompileOutput, Diagnostics> {
    // Roots: explicit source_path first, then each script's
    // parent directory (so bare filenames resolve).
    let mut roots: Vec<PathBuf> = project.source_path.clone();
    for script in &project.scripts {
        if let Some(parent) = script.parent()
            && !parent.as_os_str().is_empty()
            && !roots.contains(&parent.to_path_buf())
        {
            roots.push(parent.to_path_buf());
        }
    }
    if roots.is_empty() {
        roots.push(PathBuf::from("."));
    }
    let provider = flex_as2::FileSystemSourceProvider::with_roots(roots);
    let mut builder = flex_as2::ProgramBuilder::new(provider).with_compile_options(
        flex_as2::CompileOptions::default().with_swf_version(project.swf_version),
    );
    for script in &project.scripts {
        let Some(file_name) = script.file_name() else {
            return Err(single_diagnostic(
                Some(script.display().to_string()),
                &format!("script path `{}` has no file name", script.display()),
                "flex-as2.invalid-as2-project",
            ));
        };
        builder.add_script(&file_name.to_string_lossy());
    }
    for class in &project.classes {
        builder.add_class(class);
    }
    let program = match builder.build() {
        Ok(program) => program,
        Err(e) => {
            return Err(diagnostics_from(e.diagnostics(), e.to_string_plain()));
        }
    };
    let compiled = match program.compile() {
        Ok(compiled) => compiled,
        Err(e) => {
            return Err(diagnostics_from(e.diagnostics(), e.to_string_plain()));
        }
    };
    let swf_options = flex_as2::SwfOptions::default().with_frame_rate(project.frame_rate);
    let bytes = match compiled.to_swf(&swf_options) {
        Ok(bytes) => bytes,
        Err(e) => {
            return Err(single_diagnostic(
                None,
                &format!("SWF emission failed: {e}"),
                "flex-as2.swf",
            ));
        }
    };
    let output_path = match &project.output {
        Some(path) => path.clone(),
        None => match project.scripts.first() {
            Some(first) => first.with_extension("swf"),
            None => {
                return Err(single_diagnostic(
                    None,
                    "no output path and no scripts to derive one from",
                    "flex-as2.invalid-as2-project",
                ));
            }
        },
    };
    if let Err(e) = std::fs::write(&output_path, &bytes) {
        return Err(single_diagnostic(
            Some(output_path.display().to_string()),
            &format!("could not write output: {e}"),
            "flex-as2.io",
        ));
    }
    Ok(CompileOutput {
        output_path: Some(output_path),
        bytes,
        diagnostics: vec![],
        stdout: String::new(),
        stderr: String::new(),
        check_only: false,
    })
}
