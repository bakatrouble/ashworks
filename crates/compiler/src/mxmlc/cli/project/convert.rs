//! `--convert-config` entry point (port-only): layered
//! `flex-config.xml` documents -> one `ashworks.toml` document, written
//! to `--output` (stdout when absent). See
//! , "Converter".
//!
//! Surface (minimal port-only spellings, no Java counterpart):
//! `--convert-config=<xml>` repeatable (layered in order),
//! `--convert-main=<path>`, `--convert-kind=<application|library>`,
//! plus the existing `--output` (TOML destination here) and
//! `--flexlib` (becomes `[project] flexlib`). `-help`/`-version`
//! keep their usual precedence (fall through to the driver).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};
use clap::Parser as _;

use super::absolutize_lexical;
use super::convert_render::{RenderTarget, render};
use super::convert_xml::{ConvertInput, rebase_value};
use super::helpers::{open_error, project_error};
use super::types::TargetKind;
use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};
use crate::mxmlc::cli::extract_dup_var;
use crate::mxmlc::cli::extract_unknown_var;
use crate::mxmlc::cli::help::{HELP_SUFFIX, start_message};

/// Flags allowed alongside `--convert-config` (normalized long names).
const ALLOWED_LONGS: &[&str] = &[
    "convert-config",
    "convert-main",
    "convert-kind",
    "output",
    "flexlib",
];

fn usage_error(
    message: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> ExitCode {
    let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
        .with_code(ReportedCode::Usage);
    let _ = write!(stdout, "{}", start_message());
    let _ = writeln!(stderr, "{}", block.render());
    let _ = write!(stderr, "{HELP_SUFFIX}");
    collect_block(Some(records), &block);
    ExitCode::from(1)
}

fn emit_warning_blocks(
    blocks: &[DiagnosticBlock],
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) {
    for block in blocks {
        let rendered = block.render();
        let _ = write!(stderr, "{rendered}");
        if !rendered.ends_with('\n') {
            let _ = writeln!(stderr);
        }
        collect_block(Some(records), block);
    }
}

/// First disallowed flag token (or bare positional) in normalized
/// argv, skipping values of allowed space-form flags. `Some(name)`
/// is the display form (`--debug`, `-j`, or `(file-spec)`).
fn disallowed_flag(normalized: &[String]) -> Option<String> {
    let mut iter = normalized.iter();
    while let Some(token) = iter.next() {
        if token == "--" {
            return iter.next().map(|_| "(file-spec)".to_string());
        }
        if let Some(rest) = token.strip_prefix("--") {
            let (name, has_value) = match rest.split_once('=') {
                Some((name, _)) => (name, true),
                None => (rest, false),
            };
            if !ALLOWED_LONGS.contains(&name) {
                return Some(format!("--{name}"));
            }
            if !has_value {
                iter.next();
            }
        } else if token.starts_with('-') && token.len() > 1 {
            let rest = &token[1..];
            // `-o`, `-o=out`, and attached `-oout` are the output flag.
            if !rest.starts_with('o') {
                return Some(token.clone());
            }
            if rest == "o" {
                iter.next();
            }
        } else {
            return Some("(file-spec)".to_string());
        }
    }
    None
}

/// Conversion entry point, called from `cli::run` before project
/// mode (a converted invocation must never be hijacked by project
/// auto-discovery). Returns `Some(code)` when `--convert-config`
/// was present, `None` to fall through unchanged.
pub(crate) fn maybe_run_convert(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    custom_tokens: &[(String, String)],
    records: &DiagnosticCollector,
) -> Option<ExitCode> {
    let normalized = ash_config::normalize::normalize_java_flags(raw);
    let present = normalized
        .iter()
        .take_while(|t| t.as_str() != "--")
        .any(|t| t == "--convert-config" || t.starts_with("--convert-config="));
    // `-help`/`-version` keep their usual precedence: fall through
    // to the driver early exits (mirrors project mode).
    let help_or_version = normalized.iter().any(|t| {
        t == "--help" || t == "--version" || t.starts_with("--help=") || t.starts_with("--version=")
    });
    if !present || help_or_version {
        return None;
    }
    Some(run_convert(
        &normalized,
        stdout,
        stderr,
        custom_tokens,
        records,
    ))
}

fn parse_convert_argv(
    normalized: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> Result<MxmlcArgs, ExitCode> {
    match MxmlcArgs::try_parse_from(
        std::iter::once("mxmlc".to_string()).chain(normalized.iter().cloned()),
    ) {
        Ok(parsed) => Ok(parsed),
        Err(e) => {
            let msg = e.render().to_string();
            let message = if msg.contains("cannot be used multiple times")
                && let Some(var) = extract_dup_var(&msg)
            {
                format!("configuration variable '{var}' must only be set once")
            } else {
                let var = extract_unknown_var(&msg).unwrap_or_else(|| "?".to_string());
                format!("unknown configuration variable '{var}'")
            };
            let _ = write!(stdout, "{}", start_message());
            let _ = write!(stderr, "{}\n{HELP_SUFFIX}", {
                let block =
                    DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
                        .with_code(ReportedCode::Usage);
                let rendered = block.render();
                collect_block(Some(records), &block);
                rendered
            });
            Err(ExitCode::from(1))
        }
    }
}

fn read_inputs(
    given: &[String],
    cwd: &Path,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> Result<Vec<ConvertInput>, ExitCode> {
    let mut inputs = Vec::new();
    for name in given {
        let abs = absolutize_lexical(cwd, Path::new(name));
        match std::fs::read_to_string(&abs) {
            Ok(text) => inputs.push(ConvertInput::new(name.clone(), text, abs)),
            Err(_) => return Err(open_error(name, stdout, stderr, Some(records))),
        }
    }
    Ok(inputs)
}

fn determine_main(
    parsed: &MxmlcArgs,
    converted: &super::convert_xml::ConvertedConfig,
    cwd: &Path,
    out_base: &Path,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> Option<String> {
    if let Some(given_main) = &parsed.invocation.convert_main {
        if !converted.file_specs.is_empty() {
            let block = DiagnosticBlock::pathless_line(
                ReportedSeverity::Warning,
                "configuration variable 'file-specs' in flex-config.xml was omitted in favor of --convert-main",
            )
            .with_code(ReportedCode::Config);
            let _ = writeln!(stderr, "{}", block.render());
            collect_block(Some(records), &block);
        }
        return Some(rebase_value(given_main, cwd, out_base));
    }
    if converted.file_specs.len() == 1 {
        return Some(converted.file_specs[0].clone());
    }
    if converted.file_specs.len() > 1 {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Warning,
            format!(
                "configuration variable 'file-specs' with {} entries is not representable as a single converted [[target]] and was omitted; add [[target]] entries by hand",
                converted.file_specs.len()
            ),
        )
        .with_code(ReportedCode::Config);
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(Some(records), &block);
    }
    None
}

fn emit_output(
    out_abs: Option<&Path>,
    output_given: Option<&str>,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> ExitCode {
    if let Some(path) = out_abs {
        if std::fs::write(path, text).is_ok() {
            return ExitCode::SUCCESS;
        }
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            format!("unable to open '{}'", output_given.unwrap_or_default()),
        )
        .with_code(ReportedCode::Output);
        let _ = write!(stdout, "{}", start_message());
        let _ = write!(stderr, "{}\n{HELP_SUFFIX}", block.render());
        collect_block(Some(records), &block);
        return ExitCode::from(1);
    }
    let _ = write!(stdout, "{text}");
    ExitCode::SUCCESS
}

fn convert_kind(
    parsed: &MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> Result<TargetKind, ExitCode> {
    match parsed.invocation.convert_kind.as_deref() {
        None | Some("application") => Ok(TargetKind::Application),
        Some("library") => Ok(TargetKind::Library),
        Some(other) => Err(usage_error(
            &format!("--convert-kind must be 'application' or 'library', got '{other}'"),
            stdout,
            stderr,
            records,
        )),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "conversion entry validates argv, reads inputs and emits warnings in one reference-shaped pipeline"
)]
fn run_convert(
    normalized: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    custom_tokens: &[(String, String)],
    records: &DiagnosticCollector,
) -> ExitCode {
    let parsed = match parse_convert_argv(normalized, stdout, stderr, records) {
        Ok(parsed) => parsed,
        Err(code) => return code,
    };
    if let Some(bad) = disallowed_flag(normalized) {
        let message = if bad == "(file-spec)" {
            "--convert-config may not be combined with file-spec arguments".to_string()
        } else {
            format!("--convert-config may not be combined with '{bad}'")
        };
        return usage_error(&message, stdout, stderr, records);
    }
    if let Some((name, _)) = custom_tokens.first() {
        return usage_error(
            &format!("--convert-config may not be combined with '+{name}' token definitions"),
            stdout,
            stderr,
            records,
        );
    }
    let kind = match convert_kind(&parsed, stdout, stderr, records) {
        Ok(kind) => kind,
        Err(code) => return code,
    };
    if parsed
        .invocation
        .convert_main
        .as_deref()
        .is_some_and(|s| s.trim().is_empty())
    {
        return usage_error(
            "--convert-main requires a non-empty path",
            stdout,
            stderr,
            records,
        );
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let output_given = parsed.output.output.clone();
    let out_abs = output_given
        .as_ref()
        .map(|p| absolutize_lexical(&cwd, Path::new(p)));
    let out_base = out_abs
        .as_ref()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| cwd.clone());
    let inputs = match read_inputs(
        &parsed.invocation.convert_config,
        &cwd,
        stdout,
        stderr,
        records,
    ) {
        Ok(inputs) => inputs,
        Err(code) => return code,
    };
    let converted = match super::convert_xml::convert_files(&inputs, &out_base) {
        Ok(converted) => converted,
        Err(error) => {
            emit_warning_blocks(&error.warnings, stderr, records);
            return project_error(
                &error.path,
                &error.message,
                error.line,
                stdout,
                stderr,
                Some(records),
            );
        }
    };
    emit_warning_blocks(&converted.warnings, stderr, records);
    // Target determination: --convert-main wins, else a single XML
    // file-specs entry, else defaults-only (no [[target]]).
    let main = determine_main(&parsed, &converted, &cwd, &out_base, stderr, records);
    if parsed.invocation.convert_kind.is_some() && main.is_none() {
        return usage_error(
            "--convert-kind requires a target main source (--convert-main or a single file-specs entry in the config)",
            stdout,
            stderr,
            records,
        );
    }
    let has_output = converted.output.is_some();
    let target = main.map(|main| RenderTarget {
        main,
        kind,
        output: converted.output.clone(),
    });
    if target.is_none() && has_output {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Warning,
            "configuration variable 'output' has no [[target]] to attach to (no --convert-main and no single file-specs entry) and was omitted",
        )
        .with_code(ReportedCode::Config);
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(Some(records), &block);
    }
    let flexlib = parsed
        .tokens
        .flexlib
        .as_ref()
        .map(|v| rebase_value(v, &cwd, &out_base));
    let text = render(
        flexlib.as_deref(),
        &converted.compiler,
        target.as_ref(),
        converted.warnings.len(),
    );
    emit_output(
        out_abs.as_deref(),
        output_given.as_deref(),
        &text,
        stdout,
        stderr,
        records,
    )
}
