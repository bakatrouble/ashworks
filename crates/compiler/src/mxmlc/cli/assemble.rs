//! Assemble phase: link units → FlexMovie SWF, then write the output,
//! the link report, and the progress line.
//!
//! Mirrors the `PostLink` + `SimpleMovie`/`FlexMovie` emit tail; SWC
//! framework closure resolution follows the shared `LinkState` walk.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use ash_config::FlexConfig;

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::CompileRequest;
use super::drive::Driven;
use super::link_report;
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
) -> Option<Vec<ash_linker::LinkUnit>> {
    match super::movie_emit::link_units(driven, target, mime, jobs) {
        Ok(units) => Some(units),
        Err(message) => {
            let _ = writeln!(stderr, "{target}: Error: {message}");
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
    let Some(units) = linker_units(driven, target, mime, stderr, args.effective_jobs()) else {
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
    super::check_validate::print_component_warnings(target, text, args, stderr);
    let code = write_outputs(
        driven,
        config,
        request,
        &EmitOutputs {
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
    write_resource_bundle_list(driven, args, stderr);
    code
}

/// Artifacts for the output writer: link-report path, linked framework
/// scripts and the linked SWF bytes.
struct EmitOutputs<'a> {
    link_report: Option<&'a Path>,
    framework: &'a [ash_linker::FrameworkScript],
    swf_bytes: &'a [u8],
    reachable: &'a HashSet<String>,
    externs: &'a HashSet<String>,
    /// Configuration externs (CSS-module standard set): reported as `ext`,
    /// never as `missing`.
    forced_externs: &'a HashSet<String>,
    /// `-include-inheritance-dependencies-only` (report `external-defs`
    /// gate).
    inheritance_only: bool,
    /// Effective `-compiler.as3` (report `AS3` dep-edge gate).
    as3: bool,
    /// Defs the traversal visited without linking (report `external-defs`
    /// gate).
    traversed: &'a HashSet<String>,
    /// Closure externs first in `external-defs` (load-time RSL order).
    extern_first: &'a HashSet<String>,
}

/// Write the output SWF, the link report and the progress line.
fn write_outputs(
    driven: &Driven,
    config: &FlexConfig,
    request: &CompileRequest<'_>,
    outputs: &EmitOutputs<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let EmitOutputs {
        link_report,
        framework,
        swf_bytes,
        reachable,
        externs,
        forced_externs,
        inheritance_only,
        as3,
        traversed,
        extern_first,
    } = outputs;
    super::compile::report_phase(request, ash_driver::BuildPhase::Writing);
    // Per-target output resolution (explicit `-output`/config/derived,
    // with multi-target overrides): the single owner is `derived_output`.
    let output = super::compile::derived_output(request);
    if let Err(error) = crate::compile_api::write_primary(
        request.sink,
        Path::new(&output),
        swf_bytes,
        crate::compile_api::ArtifactKind::Swf,
    ) {
        let _ = writeln!(stderr, "Error: cannot write '{output}': {error}");
        return ExitCode::from(2);
    }

    if let Some(report_path) = link_report {
        let ctx = driven.framework_inputs.as_ref().map(|inputs| &inputs.ctx);
        let theme_sources: HashSet<String> = driven
            .theme_files
            .iter()
            .map(|theme| theme.to_string_lossy().into_owned())
            .collect();
        if let Err(error) = std::fs::write(
            report_path,
            link_report::emit_link_report_with_rsls(
                &link_report::ReportRequest {
                    input: &driven.link_input,
                    framework,
                    ctx,
                    locales: &driven.locales,
                    theme_sources: &theme_sources,
                    reachable,
                    externs,
                    forced_externs,
                    inheritance_only: *inheritance_only,
                    debug: config.compiler.debug.value,
                    as3: *as3,
                    traversed,
                    extern_first,
                },
                &driven.rsl_links,
            ),
        ) {
            let _ = writeln!(
                stderr,
                "Error: cannot write link-report '{}': {error}",
                report_path.display()
            );
            return ExitCode::from(2);
        }
    }

    // Reference prints the output absolute (`<WORKDIR>/output.swf`);
    // relativize the runner's relative `-o=output.swf` for display.
    let shown = if Path::new(&output).is_absolute() {
        output
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(&output).to_string_lossy().into_owned()
    } else {
        output
    };
    let _ = writeln!(stdout, "{shown} ({} bytes)", swf_bytes.len());
    ExitCode::SUCCESS
}

/// `-resource-bundle-list` write (`UnableToResourceBundleList` warning
/// on failure, compile still succeeds).
fn write_resource_bundle_list(driven: &Driven, args: &MxmlcArgs, stderr: &mut dyn std::fmt::Write) {
    // `-resource-bundle-list` write (`UnableToResourceBundleList` warning
    // on failure, compile still succeeds).
    if let Some(list_path) = &args.swc_rsl.resource_bundle_list {
        let mut names: Vec<String> = Vec::new();
        for unit in &driven.link_input.units {
            for name in &unit.assets.resource_bundle_history {
                let name = name.to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        let body = if names.is_empty() {
            String::new()
        } else {
            format!("{}\n", names.join("\n"))
        };
        if std::fs::write(list_path, body).is_err() {
            let _ = writeln!(
                stderr,
                "Warning: Unable to resource bundle list to {list_path}."
            );
        }
    }
}
