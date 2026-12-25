//! `--check` assembly validation: the pre-link diagnostics the full
//! assemble computes (framework closure, `[SWF(...)]` gates, RSL
//! progress, `CompiledAsAComponent` warnings), without the movie
//! link or any output write. Extracted from `assemble` for the
//! layout cap.

use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::CompileRequest;
use super::drive::Driven;

/// Typed `CompiledAsAComponent` warning block (a bare `Warning:` line).
#[derive(Debug, Clone)]
pub(crate) struct ComponentWarningBlock(DiagnosticBlock);

impl ComponentWarningBlock {
    pub(crate) fn new(message: String) -> Self {
        Self(
            DiagnosticBlock::pathless_line(ReportedSeverity::Warning, message)
                .with_code(ReportedCode::PreLink),
        )
    }

    pub(crate) fn render(&self) -> String {
        self.0.render()
    }

    pub(crate) fn record(&self) -> &ash_resolve::ReportedRecord {
        self.0.record()
    }
}

/// `PreLink.CompiledAsAComponent` warnings (see `component_warn`).
pub(crate) fn print_component_warnings(
    target: &str,
    text: &str,
    args: &MxmlcArgs,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) {
    for warning in
        super::component_warn::compiled_component_warnings(target, text, &args.swc_rsl.includes)
    {
        let _ = writeln!(stderr, "{}", warning.render());
        if let Some(collector) = records {
            collector.extend(vec![warning.record().clone()]);
        }
    }
}

/// `--check` validation: the assembly inputs and pre-link movie
/// validation the full assemble computes, minus the movie link, the
/// SWF/link-report/resource-bundle-list writes and the
/// `"{output} ({len} bytes)"` progress line. Diagnostics and exit
/// codes from embed collection, framework closure, `[SWF(...)]`
/// gates, RSL progress and component warnings are identical to a
/// full compile; link-only and write-only failures are the documented
/// exceptions.
pub(crate) fn validate_only(
    driven: &Driven,
    request: &CompileRequest<'_>,
    mime: &str,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let target = request.target;
    let args: &MxmlcArgs = request.args;
    let config: &FlexConfig = request.config;
    let resolved = match super::assemble::resolve_assembly(driven, request, mime, stderr) {
        Ok(resolved) => resolved,
        Err(code) => return code,
    };
    let movie_request = super::movie_emit::MovieRequest {
        units: &resolved.units,
        framework: &resolved.resolution.framework_scripts,
        externs: &resolved.externs,
        extra: &driven.extra,
        args,
        config,
        target,
        mime,
        text,
        frames: &driven.frames,
        rsl_links: &driven.rsl_links,
        rsl_configured: driven.rsl_configured,
        runtime_urls: &driven.runtime_urls,
        reachable: &resolved.reachable,
    };
    if let Err(code) =
        super::movie_emit::validate_movie(&movie_request, stdout, stderr, request.records)
    {
        return code;
    }
    print_component_warnings(target, text, args, stderr, request.records);
    ExitCode::SUCCESS
}
