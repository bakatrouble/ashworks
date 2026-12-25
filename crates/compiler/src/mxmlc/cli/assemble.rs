//! Assemble phase: link units → FlexMovie SWF, then write the output,
//! the link report, and the progress line.
//!
//! Mirrors the `PostLink` + `SimpleMovie`/`FlexMovie` emit tail; SWC
//! framework closure resolution follows the shared `LinkState` walk.

use std::collections::HashSet;
use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::CompileRequest;
use super::drive::Driven;
use super::driver_typed::DiagnosticCollector;
use crate::mxmlc::movie::reach::reachable_unit_names;

/// Linker units for the driven compile. (Non-fatal unit diagnostics
/// already printed in `drive` before post-driver checks.) A failed
/// `[Embed]` staging is reported as a compile error (`None`).
fn linker_units(
    driven: &Driven,
    target: &str,
    mime: &str,
    stderr: &mut dyn std::fmt::Write,
    jobs: usize,
    records: Option<&DiagnosticCollector>,
) -> Option<Vec<ash_linker::LinkUnit>> {
    match super::movie_emit::link_units(driven, target, mime, jobs) {
        Ok(units) => Some(units),
        Err(message) => {
            let block = DiagnosticBlock::file_line(target, ReportedSeverity::Error, message)
                .with_code(ReportedCode::Link);
            let _ = writeln!(stderr, "{}", block.render());
            super::driver_typed::collect_block(records, &block);
            None
        }
    }
}

/// Reachability and the framework closure, iterated to a fixed point over
/// locale bundles: a linked script's `[ResourceBundle]` edge roots the
/// compiled `.properties` unit that provides it, so the set is recomputed
/// until no new bundle appears.
#[expect(
    clippy::too_many_arguments,
    reason = "bundle fixed-point inputs threaded verbatim; grouping churns the single call site"
)]
fn resolve_with_bundles(
    units: &[ash_linker::LinkUnit],
    local_defs: &HashSet<String>,
    driven: &Driven,
    extra_roots: &[String],
    args: &MxmlcArgs,
    target: &str,
    forced_externs: &HashSet<String>,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(HashSet<String>, super::closure::FrameworkResolution), ExitCode> {
    let mut rb_roots: Vec<String> = super::closure::user_bundle_roots(driven);
    loop {
        let mut roots = extra_roots.to_vec();
        roots.extend(rb_roots.iter().cloned());
        let reachable = reachable_unit_names(units, &roots);
        let resolution = super::closure::resolve_framework_closure(
            &super::closure::ClosureRequest {
                units,
                reachable: &reachable,
                local_defs,
                framework_inputs: driven.framework_inputs.as_deref(),
                extra_roots: &roots,
                // `-include-inheritance-dependencies-only`: plain `s`/`e`
                // dependency edges never traverse (reference `LinkState`).
                inheritance_only: args.swc_rsl.include_inheritance_dependencies_only == Some(true),
                target,
                locales: &driven.locales,
                forced_externs,
            },
            stderr,
            records,
        )?;
        let more = super::closure::rb_unit_roots(
            &resolution.framework_scripts,
            units,
            &driven.locales,
            &rb_roots,
        );
        if more.is_empty() {
            return Ok((reachable, resolution));
        }
        rb_roots.extend(more);
    }
}

/// `CssCompiler.preprocess` externs: a CSS-module target links its
/// generated `StyleModule`/factory against the loading SWF's classes, so
/// the standard set is external there (never linked into the module).
fn css_forced_externs(mime: &str) -> HashSet<String> {
    if mime == ash_resolve::mime::CSS {
        ash_as3::adapters::STANDARD_EXTERNS
            .iter()
            .map(|def| (*def).to_string())
            .collect()
    } else {
        HashSet::new()
    }
}

/// Assembly inputs shared by the full link and by `--check`
/// validation (`check_validate`): linker units (embed collection),
/// the reachable set, the framework closure, and the extern sets.
pub(crate) struct ResolvedAssembly {
    pub(crate) units: Vec<ash_linker::LinkUnit>,
    pub(crate) reachable: HashSet<String>,
    pub(crate) resolution: super::closure::FrameworkResolution,
    pub(crate) externs: HashSet<String>,
    pub(crate) forced_externs: HashSet<String>,
}

pub(crate) fn resolve_assembly(
    driven: &Driven,
    request: &CompileRequest<'_>,
    mime: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Result<ResolvedAssembly, ExitCode> {
    let target = request.target;
    let args: &MxmlcArgs = request.args;
    let Some(units) = linker_units(
        driven,
        target,
        mime,
        stderr,
        args.effective_jobs(),
        request.records,
    ) else {
        return Err(ExitCode::from(1));
    };
    let local_defs = super::movie_emit::local_definitions(&units);
    let forced_externs = css_forced_externs(mime);
    let extra_roots = super::assemble_roots::extra_link_roots(driven, request);
    // Reachable units only (reference `DependencyWalker.traverse`): the
    // closure, the frame export and the link report all hang off this set.
    let (reachable, resolution) = resolve_with_bundles(
        &units,
        &local_defs,
        driven,
        &extra_roots,
        args,
        target,
        &forced_externs,
        stderr,
        request.records,
    )?;
    let framework_linked: HashSet<String> = resolution
        .framework_scripts
        .iter()
        .flat_map(|script| script.defs.iter().cloned())
        .collect();
    // A configuration extern the loader frame resolved (the loader-class
    // closure) is linked after all (`LinkState.resolve` removes it from
    // `extdefs` when `allowExternal` is false), so it stops being external.
    let forced_externs: HashSet<String> = forced_externs
        .into_iter()
        .filter(|def| !framework_linked.contains(def))
        .collect();
    let externs = super::movie_emit::collect_externs(
        driven,
        &framework_linked,
        &resolution.framework_externs,
        &forced_externs,
    );
    Ok(ResolvedAssembly {
        units,
        reachable,
        resolution,
        externs,
        forced_externs,
    })
}

/// Link the driven units and write outputs. Exit codes mirror the
/// single-file pipeline (link errors → 1, bad CLI movie values → 2,
/// unwritable outputs → 2).
pub(crate) fn link_and_write(
    driven: &Driven,
    request: &CompileRequest<'_>,
    mime: &str,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    bench: &mut dyn ash_driver::Benchmark,
) -> ExitCode {
    super::compile::report_phase(request, ash_driver::BuildPhase::Linking);
    let target = request.target;
    let args: &MxmlcArgs = request.args;
    let config: &FlexConfig = request.config;
    let link_report = request.link_report;
    let ResolvedAssembly {
        units,
        reachable,
        resolution,
        externs,
        forced_externs,
    } = match resolve_assembly(driven, request, mime, stderr) {
        Ok(resolved) => resolved,
        Err(code) => return code,
    };
    let super::closure::FrameworkResolution {
        framework_scripts,
        framework_externs,
        traversed,
    } = resolution;
    // Java `benchmark(Linking)` (`LinkerAPI.java:52`) lands after the
    // link generate; the mark is recorded here (its duration spans
    // the closure resolution above) and printed with the tail marks.
    bench.mark_plain("Linking...");
    let swf_bytes = match super::movie_emit::assemble_movie(
        &super::movie_emit::MovieRequest {
            units: &units,
            framework: &framework_scripts,
            externs: &externs,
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
            reachable: &reachable,
        },
        stdout,
        stderr,
        request.records,
    ) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    // Java `benchmark(Optimizing)` (`LinkerAPI.java:64`, postLink) and
    // `benchmark(SWFEncoding)` (`CompilerAPI.java:4639`, encode): the
    // port folds postLink + encode into `assemble_movie`, so both
    // durations span only the since-`Linking` tail (see residue §10).
    bench.mark_plain("Optimizing...");
    bench.mark_plain("SWF Encoding...");
    for line in bench.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
    super::check_validate::print_component_warnings(target, text, args, stderr, request.records);
    let code = super::assemble_write::write_outputs(
        driven,
        config,
        request,
        &super::assemble_write::EmitOutputs {
            link_report,
            framework: &framework_scripts,
            swf_bytes: &swf_bytes,
            reachable: &reachable,
            externs: &externs,
            forced_externs: &forced_externs,
            inheritance_only: args.swc_rsl.include_inheritance_dependencies_only == Some(true),
            as3: args.compiler.as3.unwrap_or(config.compiler.as3.value),
            traversed: &traversed,
            extern_first: &framework_externs,
        },
        stdout,
        stderr,
    );
    super::assemble_write::write_resource_bundle_list(driven, args, stderr, request.records);
    code
}
