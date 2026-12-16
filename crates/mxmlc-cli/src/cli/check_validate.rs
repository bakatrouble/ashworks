//! `--check` assembly validation: the pre-link diagnostics the full
//! assemble computes (framework closure, `[SWF(...)]` gates, RSL
//! progress, `CompiledAsAComponent` warnings), without the movie
//! link or any output write. Extracted from `assemble` for the
//! layout cap; see `docs/workflow/check-mode.md` for the phase map
//! and the link/write-phase exceptions.

use std::process::ExitCode;

use flex_config::FlexConfig;

use super::compile::CompileRequest;
use super::config_args::mxmlc_args::MxmlcArgs;
use super::drive::Driven;

/// `PreLink.CompiledAsAComponent` warnings (see `component_warn`).
pub(crate) fn print_component_warnings(
    target: &str,
    text: &str,
    args: &MxmlcArgs,
    stderr: &mut dyn std::fmt::Write,
) {
    for line in
        super::component_warn::compiled_component_warnings(target, text, &args.swc_rsl.includes)
    {
        let _ = writeln!(stderr, "{line}");
    }
}

/// `--check` validation: the assembly inputs and pre-link movie
/// validation the full assemble computes, minus the movie link, the
/// SWF/link-report/resource-bundle-list writes and the
/// `"{output} ({len} bytes)"` progress line. Diagnostics and exit
/// codes from embed collection, framework closure, `[SWF(...)]`
/// gates, RSL progress and component warnings are identical to a
/// full compile; link-only and write-only failures are the documented
/// exceptions (see `docs/workflow/check-mode.md`).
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
    if let Err(code) = super::movie_emit::validate_movie(&movie_request, stdout, stderr) {
        return code;
    }
    print_component_warnings(target, text, args, stderr);
    ExitCode::SUCCESS
}
