//! The one-shot compile runs: typed [`crate::compile`] and the
//! argv-level [`crate::compile_argv`] seam. Both capture the pipeline's
//! stdout/stderr, recover the numeric exit code, and (on success) read
//! back the output bytes the pipeline wrote — no stubbed success path.
//! Unbounded modes (watch) are out of contract here: they never
//! terminate and need live writers, so they stay on the direct
//! `cli::run` entries (see `docs/workflow/flex13-library-api.md`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::diagnostics::{Diagnostic, Diagnostics, OUTPUT_UNREADABLE_CODE, Severity};
use crate::project::{Project, TargetKind};

/// Successful compile result: the written output plus everything the
/// pipeline printed (warnings live in `diagnostics`; errors cannot
/// occur on `Ok`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompileOutput {
    /// Where the output was written (derived when the project or argv
    /// left it implicit and it could be recovered); `None` when the
    /// pipeline wrote somewhere the facade cannot know (e.g. output
    /// named only inside a config file).
    pub output_path: Option<PathBuf>,
    /// Exact bytes of the output file (the `library.swf` payload for
    /// library directory output). Empty in check mode.
    pub bytes: Vec<u8>,
    /// Warnings captured from the successful run, in emission order.
    pub diagnostics: Vec<Diagnostic>,
    /// Verbatim captured stdout (Loading lines, progress, banner).
    pub stdout: String,
    /// Verbatim captured stderr (warnings; the raw text the CLI
    /// printed, preserved so delegating CLIs re-emit it byte-identically).
    pub stderr: String,
    /// Whether this was a `--check` run (no writes performed).
    pub check_only: bool,
}

/// Recover the numeric status from an `ExitCode` (no public accessor).
/// Equality against `ExitCode::from(n)` is by the wrapped status on
/// this toolchain; the fallback is unreachable in practice and keeps
/// failure-safety (a non-zero code) if that ever changes.
fn exit_code_of(code: ExitCode) -> u8 {
    for n in 0..=255_u8 {
        if code == ExitCode::from(n) {
            return n;
        }
    }
    1
}

/// Run one pipeline invocation with in-memory writers.
fn run_capture(kind: TargetKind, argv: &[String]) -> (u8, String, String) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = match kind {
        TargetKind::Application => flex_sdk_cli::mxmlc::cli::run(argv, &mut stdout, &mut stderr),
        TargetKind::Library => flex_sdk_cli::compc::run(argv, &mut stdout, &mut stderr),
    };
    (exit_code_of(code), stdout, stderr)
}

/// Read the bytes a successful pipeline run wrote at `path` (a
/// directory output reads its `library.swf` payload, the SWC tree
/// member `compc` guarantees).
fn read_output_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let file = if path.is_dir() {
        path.join("library.swf")
    } else {
        path.to_path_buf()
    };
    std::fs::read(&file).map_err(|e| format!("cannot read output '{}': {e}", file.display()))
}

/// Compile a typed [`Project`] end-to-end through the real pipelines.
///
/// # Errors
///
/// Returns [`Diagnostics`] with the parsed records, raw captured
/// stdout/stderr, and the numeric exit code on any non-zero pipeline
/// exit, on structural project misuse (before compiling), or when a
/// reported success left no readable output.
pub fn compile(project: &Project) -> Result<CompileOutput, Diagnostics> {
    project.validate()?;
    let argv = project.argv();
    let (exit_code, stdout, stderr) = run_capture(project.kind, &argv);
    if exit_code != 0 {
        return Err(Diagnostics::from_capture(exit_code, stdout, stderr));
    }
    let output_path = project.resolved_output();
    let diagnostics: Vec<Diagnostic> =
        flex_compiler_core::structdiag::parse_text_diagnostics(&stderr)
            .iter()
            .map(Diagnostic::from)
            .collect();
    if project.check_only {
        return Ok(CompileOutput {
            output_path,
            bytes: Vec::new(),
            diagnostics,
            stdout,
            stderr,
            check_only: true,
        });
    }
    let bytes = match &output_path {
        Some(path) => match read_output_bytes(path) {
            Ok(bytes) => bytes,
            Err(message) => {
                let mut all = Diagnostics::from_parts(diagnostics, 1, stdout, stderr);
                all.push(Diagnostic {
                    file: output_path
                        .clone()
                        .map(|p| p.to_string_lossy().into_owned()),
                    line: None,
                    column: None,
                    severity: Severity::Error,
                    message,
                    code: Some(OUTPUT_UNREADABLE_CODE.to_string()),
                });
                return Err(all);
            }
        },
        None => Vec::new(),
    };
    Ok(CompileOutput {
        output_path,
        bytes,
        diagnostics,
        stdout,
        stderr,
        check_only: false,
    })
}

/// Compile via raw pipeline argv (the seam for existing argv
/// consumers such as `flex-cli`). Output bytes are recovered when the
/// argv names the output (`-output`/`--output`/`-o`, `=` or separate
/// forms) and the file is readable; otherwise `bytes` is empty and
/// `output_path` is `None` — the compile result itself is unaffected.
///
/// Watch argv is out of contract (unbounded; see module docs).
///
/// # Errors
///
/// Same [`Diagnostics`] contract as [`compile`].
pub fn compile_argv(argv: &[String], kind: TargetKind) -> Result<CompileOutput, Diagnostics> {
    let (exit_code, stdout, stderr) = run_capture(kind, argv);
    if exit_code != 0 {
        return Err(Diagnostics::from_capture(exit_code, stdout, stderr));
    }
    let check_only = argv
        .iter()
        .any(|arg| arg == "--check" || arg == "-check" || arg.starts_with("--check="));
    let output_path = scan_output_path(argv);
    let diagnostics: Vec<Diagnostic> =
        flex_compiler_core::structdiag::parse_text_diagnostics(&stderr)
            .iter()
            .map(Diagnostic::from)
            .collect();
    let bytes = if check_only {
        Vec::new()
    } else {
        output_path
            .as_deref()
            .and_then(|path| read_output_bytes(path).ok())
            .unwrap_or_default()
    };
    Ok(CompileOutput {
        output_path,
        bytes,
        diagnostics,
        stdout,
        stderr,
        check_only,
    })
}

/// Recover `--output`/`-output`/`-o` values from argv (`=` and
/// separate-arg forms; the attached `-o<path>` form is deliberately
/// not guessed, since it collides with long-flag prefixes).
fn scan_output_path(argv: &[String]) -> Option<PathBuf> {
    let mut iter = argv.iter().peekable();
    while let Some(arg) = iter.next() {
        for flag in ["--output=", "-output=", "-o="] {
            if let Some(value) = arg.strip_prefix(flag)
                && !value.is_empty()
            {
                return Some(PathBuf::from(value));
            }
        }
        if (arg == "--output" || arg == "-output" || arg == "-o")
            && let Some(value) = iter.next()
        {
            return Some(PathBuf::from(value));
        }
    }
    None
}
