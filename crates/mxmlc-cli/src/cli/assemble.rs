//! Assemble phase: link units → FlexMovie SWF, then write the output,
//! the link report, and the progress line.
//!
//! Mirrors the `PostLink` + `SimpleMovie`/`FlexMovie` emit tail; SWC
//! framework closure resolution follows the shared `LinkState` walk.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use flex_config::FlexConfig;

use super::args::Args;
use super::compile::CompileRequest;
use super::drive::Driven;
use super::link_report;

/// Linker units for the driven compile. (Non-fatal unit diagnostics
/// already printed in `drive` before post-driver checks.) A failed
/// `[Embed]` staging is reported as a compile error (`None`).
fn linker_units(
    driven: &Driven,
    target: &str,
    mime: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Vec<flex_linker::LinkUnit>> {
    match super::movie_emit::link_units(driven, target, mime) {
        Ok(units) => Some(units),
        Err(message) => {
            let _ = writeln!(stderr, "{target}: Error: {message}");
            None
        }
    }
}

/// Forced link roots: `-frames.frame` classes (frame export), the `[Frame]`
/// extra classes of the compiled units, and `-includes` (mxmlc spelling of
/// compc `-include-classes`, like Java's `getIncludeClasses`), colon-folded
/// like the catalog defs.
fn extra_link_roots(driven: &Driven, args: &Args, target: &str) -> Vec<String> {
    let mut extra_roots: Vec<String> = Vec::new();
    for frame in &driven.frames {
        extra_roots.extend(frame.classes.iter().cloned());
    }
    for unit in &driven.link_input.units {
        for class in &unit.extra_classes {
            if !extra_roots.contains(class) {
                extra_roots.push(class.clone());
            }
        }
    }
    for value in &args.swc.includes {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                let colon = flex_swc::names::to_colon(piece);
                if !extra_roots.contains(&colon) {
                    extra_roots.push(colon);
                }
            }
        }
    }
    // A stylesheet main boots through its generated module factory
    // (`FlexBootstrap::preloaded`), which no other unit references.
    if target.to_ascii_lowercase().ends_with(".css") {
        for unit in &driven.link_input.units {
            for def in &unit.definitions {
                if def.ends_with("_mx_core_FlexModuleFactory") && !extra_roots.contains(def) {
                    extra_roots.push(def.clone());
                }
            }
        }
    }
    // Force-link bytecode-only generated classes (PreLink.java:2667-2670).
    extra_roots.extend(super::closure::forced_generated_roots(
        &driven.link_input.units,
    ));
    extra_roots
}

/// Reachability and the framework closure, iterated to a fixed point over
/// locale bundles: a linked script's `[ResourceBundle]` edge roots the
/// compiled `.properties` unit that provides it, so the set is recomputed
/// until no new bundle appears.
#[allow(
    clippy::too_many_arguments,
    reason = "bundle fixed-point inputs threaded verbatim; grouping churns the single call site"
)]
fn resolve_with_bundles(
    units: &[flex_linker::LinkUnit],
    local_defs: &HashSet<String>,
    driven: &Driven,
    extra_roots: &[String],
    args: &Args,
    target: &str,
    forced_externs: &HashSet<String>,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(HashSet<String>, super::closure::FrameworkResolution), ExitCode> {
    let mut rb_roots: Vec<String> = super::closure::user_bundle_roots(driven);
    loop {
        let mut roots = extra_roots.to_vec();
        roots.extend(rb_roots.iter().cloned());
        let reachable = crate::movie::reach::reachable_unit_names(units, &roots);
        let resolution = super::closure::resolve_framework_closure(
            &super::closure::ClosureRequest {
                units,
                reachable: &reachable,
                local_defs,
                framework_inputs: driven.framework_inputs.as_ref(),
                extra_roots: &roots,
                // `-include-inheritance-dependencies-only`: plain `s`/`e`
                // dependency edges never traverse (reference `LinkState`).
                inheritance_only: args.swc.include_inheritance_dependencies_only == Some(true),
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
    if mime == flex_compiler_core::mime::CSS {
        flex_compiler_core::STANDARD_EXTERNS
            .iter()
            .map(|def| (*def).to_string())
            .collect()
    } else {
        HashSet::new()
    }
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
) -> ExitCode {
    let target = request.target;
    let args: &Args = request.args;
    let config: &FlexConfig = request.config;
    let link_report = request.link_report;
    let Some(units) = linker_units(driven, target, mime, stderr) else {
        return ExitCode::from(1);
    };
    let local_defs = super::movie_emit::local_definitions(&units);
    let forced_externs = css_forced_externs(mime);
    let extra_roots = extra_link_roots(driven, args, target);
    // Reachable units only (reference `DependencyWalker.traverse`): the
    // closure, the frame export and the link report all hang off this set.
    let (reachable, resolution) = match resolve_with_bundles(
        &units,
        &local_defs,
        driven,
        &extra_roots,
        args,
        target,
        &forced_externs,
        stderr,
    ) {
        Ok(found) => found,
        Err(code) => return code,
    };
    let super::closure::FrameworkResolution {
        framework_scripts,
        framework_externs,
        traversed,
    } = resolution;
    let framework_linked: HashSet<String> = framework_scripts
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
        &framework_externs,
        &forced_externs,
    );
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
    if args.swc.benchmark == Some(true) {
        let _ = writeln!(stdout, "Linking... 0ms");
        let _ = writeln!(stdout, "Optimizing... 0ms");
        let _ = writeln!(stdout, "SWF Encoding... 0ms");
    }
    for line in super::component_warn::compiled_component_warnings(target, text, &args.swc.includes)
    {
        let _ = writeln!(stderr, "{line}");
    }
    let code = write_outputs(
        driven,
        config,
        target,
        &EmitOutputs {
            link_report,
            framework: &framework_scripts,
            swf_bytes: &swf_bytes,
            reachable: &reachable,
            externs: &externs,
            forced_externs: &forced_externs,
            inheritance_only: args.swc.include_inheritance_dependencies_only == Some(true),
            as3: args.swc.dotted.as3.unwrap_or(config.compiler.as3.value),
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
    framework: &'a [flex_linker::FrameworkScript],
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
    target: &str,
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
    let output = match &config.output {
        Some(tracked) => tracked.value.clone(),
        None => Path::new(target)
            .with_extension(if driven.projector_exe { "exe" } else { "swf" })
            .to_string_lossy()
            .into_owned(),
    };
    if let Err(error) = std::fs::write(&output, swf_bytes) {
        let _ = writeln!(stderr, "Error: cannot write '{output}': {error}");
        return ExitCode::from(2);
    }

    if let Some(report_path) = link_report {
        let ctx = driven.framework_inputs.as_ref().map(|inputs| &inputs.ctx);
        let extern_seed: &[(i64, Vec<String>)] = driven
            .framework_inputs
            .as_ref()
            .map_or(&[], |inputs| inputs.extern_seed.as_slice());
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
                    extern_seed,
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
fn write_resource_bundle_list(driven: &Driven, args: &Args, stderr: &mut dyn std::fmt::Write) {
    // `-resource-bundle-list` write (`UnableToResourceBundleList` warning
    // on failure, compile still succeeds).
    if let Some(list_path) = &args.swc.resource_bundle_list {
        let mut names: Vec<String> = Vec::new();
        for unit in &driven.link_input.units {
            for name in &unit.resource_bundle_history {
                if !names.contains(name) {
                    names.push(name.clone());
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
