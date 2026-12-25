//! Entry helpers for `ashworks.toml` project mode: argv surgery for the
//! recursive per-target runs, project discovery, and the shaped
//! error banners. Extracted verbatim from `mod.rs` under the
//! 400-line layout cap.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::super::driver_typed::{DiagnosticCollector, collect_block};
use super::super::help::{HELP_SUFFIX, start_message};
use super::resolve::{TargetConfig, resolve_path};
use super::types::{ProjectFile, TargetKind};

pub(super) fn strip_project_flag(normalized: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(normalized.len());
    let mut iter = normalized.iter().peekable();
    let mut after_dashdash = false;
    while let Some(token) = iter.next() {
        if after_dashdash {
            out.push(token.clone());
            continue;
        }
        if token == "--" {
            after_dashdash = true;
            out.push(token.clone());
            continue;
        }
        if token == "--project" || token == "--target" {
            iter.next();
            continue;
        }
        if token.starts_with("--project=") || token.starts_with("--target=") {
            continue;
        }
        out.push(token.clone());
    }
    out
}

/// Nearest `ashworks.toml` at or above `cwd`, if any.
pub(super) fn discover(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .map(|dir| dir.join("ashworks.toml"))
        .find(|candidate| candidate.is_file())
}

pub(super) fn open_error(
    shown: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> ExitCode {
    let block = DiagnosticBlock::file_line(
        "command line",
        ReportedSeverity::Error,
        format!("unable to open '{shown}'"),
    )
    .with_code(ReportedCode::Config);
    let _ = write!(stdout, "{}", start_message());
    let _ = write!(stderr, "{}\n{HELP_SUFFIX}", block.render());
    collect_block(records, &block);
    ExitCode::from(1)
}

pub(super) fn project_error(
    shown: &str,
    message: &str,
    line: Option<usize>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> ExitCode {
    let block = match line {
        Some(line) => DiagnosticBlock::file_positioned_line(
            shown,
            u32::try_from(line).unwrap_or(u32::MAX),
            ReportedSeverity::Error,
            message,
        ),
        None => DiagnosticBlock::file_error(shown, message),
    }
    .with_code(ReportedCode::Config);
    let _ = write!(stdout, "{}", start_message());
    let _ = write!(stderr, "{}", block.render());
    if line.is_some() {
        let _ = writeln!(stderr);
    }
    collect_block(records, &block);
    ExitCode::from(1)
}

/// Re-emit `+name=value` token definitions stripped by the outer
/// pre-scan, so recursive per-target runs see the same token context.
pub(super) fn reconstruct_tokens(custom_tokens: &[(String, String)]) -> Vec<String> {
    custom_tokens
        .iter()
        .map(|(name, value)| format!("+{name}={value}"))
        .collect()
}

/// A target carrying only the shared `[compiler]` defaults (used when a
/// CLI file-spec supplies the main source and matches no `[[target]]`).
pub(super) fn defaults_target(
    project: &ProjectFile,
    project_dir: &Path,
    main: String,
) -> TargetConfig {
    TargetConfig {
        name: None,
        kind: TargetKind::Application,
        main,
        output: None,
        flexlib: project
            .project
            .flexlib
            .as_deref()
            .map(|v| resolve_path(project_dir, v)),
        compiler: project.resolved_defaults(project_dir),
    }
}
