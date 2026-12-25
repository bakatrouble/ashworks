//! Movie emit phase: link units, externs and FlexMovie settings into
//! the output SWF bytes (extracted from `assemble::link_and_write`).

use super::movie_progress::{absolute_target, emit_rsl_progress};
use super::root_class::root_class_of;
use std::collections::HashSet;
use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::drive::Driven;
use super::driver_typed::{DiagnosticCollector, collect_block};
use super::framework;
use crate::mxmlc::movie;
use crate::mxmlc::staging::ExtraConfig;
use crate::mxmlc::staging::FrameEntry;

/// Link units from the driven input (root = the target's own source);
/// ABCs are the driver's real `generate` bytes (stub fallback).
/// Each unit builds (incl. its `[Embed]` file reads) on the
/// resolved shared movie pool at every `jobs` (`1` = pool of
/// one worker) and collects in unit order — the first staging
/// error in unit order surfaces exactly as serial (slice 25;
/// always pool, never inline).
pub(crate) fn link_units(
    driven: &Driven,
    target: &str,
    mime: &str,
    jobs: usize,
) -> Result<Vec<ash_linker::LinkUnit>, String> {
    // Compiled-unit ABC payloads are the driver's real `generate` output;
    // framework classes link their real `library.swf` ABCs (dependency
    // closure over the SWC context, prereq-ordered like the
    // `SimpleMovie`/`FlexMovie` frame export), merged per frame like
    // `PostLink` (see the `movie` module).
    let root_name = ash_resolve::Source::file(target, mime).name;
    let units = &driven.link_input.units;
    let pool = movie::frame_abcs::cached_pool(crate::resolve_threads(jobs, units.len()));
    let outcomes: Vec<Result<ash_linker::LinkUnit, String>> = pool.install(|| {
        use rayon::prelude::*;
        units
            .par_iter()
            .map(|unit| build_link_unit(unit, &root_name, &driven.source_path_dirs))
            .collect()
    });
    let mut out = Vec::with_capacity(units.len());
    for outcome in outcomes {
        out.push(outcome?);
    }
    Ok(out)
}

/// One driven unit as a [`ash_linker::LinkUnit`] (pure per unit:
/// field clones plus that unit's embed file reads).
fn build_link_unit(
    unit: &ash_resolve::CompilationUnit,
    root_name: &str,
    source_path_dirs: &[std::path::PathBuf],
) -> Result<ash_linker::LinkUnit, String> {
    Ok(ash_linker::LinkUnit {
        name: unit.source_name.clone(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        // Java `CompilationUnit.inheritance` → `CULinkable` `pre`.
        inherits: unit
            .deps
            .list
            .iter()
            .filter(|dep| dep.kind.contains(ash_ids::DepKinds::INHERITANCE))
            .map(|dep| dep.name)
            .collect(),
        references: unit.deps.names().collect(),
        dep_kinds: unit.deps.list.iter().map(|dep| dep.kind).collect(),
        abc: unit
            .generated
            .bytes()
            .map_or_else(ash_linker::minimal_abc_bytes, <[u8]>::to_vec),
        is_root: unit.source_name == root_name,
        embeds: super::unit_embeds::unit_embeds(unit, source_path_dirs)?,
        extra_classes: unit.defs.extra_classes().map(|q| q.to_string()).collect(),
        // `CompilationUnit.loaderClass` (`CompilationUnit.java:119`,
        // `SyntaxTreeEvaluator.java:574-577`): the port records it in
        // the `mxml.frame_factory` context at parse time
        // (`adapters/mxml/frame_factory.rs:35`).
        loader_class: unit
            .context
            .get("frame.loader_class")
            .or_else(|| unit.context.get("mxml.frame_factory"))
            .filter(|class| !class.is_empty())
            .map(str::to_string),
        // `CULinkable.java:47` unions the resolved bundle defs into
        // each script's deps; `FlexMovie.java:137` seeds them on the
        // frame. Carried here so both consumers can use them.
        resource_bundles: unit
            .assets
            .resource_bundles
            .iter()
            .map(ToString::to_string)
            .collect(),
    })
}

/// In-set definitions (Java shared `LinkState`; no version stamp).
pub(crate) fn local_definitions(units: &[ash_linker::LinkUnit]) -> HashSet<String> {
    let mut local_defs: HashSet<String> = HashSet::new();
    for unit in units {
        if ash_linker::is_version_stamp(&unit.name, &unit.definitions) {
            continue;
        }
        for def in &unit.definitions {
            local_defs.insert(def.clone());
        }
    }
    local_defs
}

/// Externs for the link: in-set/linked defs excluded; SWC/player-owned
/// externs plus closure-computed extern-linkage defs included.
pub(crate) fn collect_externs(
    driven: &Driven,
    framework_linked: &HashSet<String>,
    framework_externs: &HashSet<String>,
    forced_externs: &HashSet<String>,
) -> HashSet<String> {
    let mut externs: HashSet<String> = HashSet::new();
    for reference in framework_externs {
        externs.insert(reference.clone());
    }
    for reference in forced_externs {
        externs.insert(reference.clone());
    }
    for input_unit in &driven.link_input.units {
        let import_names: Vec<String> = input_unit
            .deps
            .list
            .iter()
            .map(|dep| dep.name.to_string())
            .filter(|dep| dep.contains('.'))
            .collect();
        let imports: Vec<&str> = import_names.iter().map(String::as_str).collect();
        for reference in &input_unit.deps.list {
            let dotted = reference.name.to_string();
            if framework_linked.contains(dotted.as_str()) {
                continue;
            }
            if framework::dep_satisfied(
                &dotted,
                &imports,
                &driven.symbols,
                &driven.link_input.units,
            ) {
                externs.insert(dotted);
            }
        }
    }
    externs
}

/// One movie-assembly request (keeps the parameter list small).
pub(crate) struct MovieRequest<'a> {
    pub units: &'a [ash_linker::LinkUnit],
    pub framework: &'a [ash_linker::FrameworkScript],
    pub externs: &'a HashSet<String>,
    pub extra: &'a ExtraConfig,
    pub args: &'a MxmlcArgs,
    pub config: &'a FlexConfig,
    pub target: &'a str,
    pub mime: &'a str,
    pub text: &'a str,
    /// Strict `-frames.frame` entries (config + CLI merged in staging).
    pub frames: &'a [FrameEntry],
    /// Dynamic RSL link entries (empty when statically linked).
    pub rsl_links: &'a [ash_linker::RslLink],
    /// `true` when RSLs are configured (header vs warning fork).
    pub rsl_configured: bool,
    /// Bare `-runtime-shared-libraries` URLs (loader runtime list).
    pub runtime_urls: &'a [String],
    /// Units reachable from the link roots (frame export + report filter).
    pub reachable: &'a HashSet<String>,
}

/// Output of [`validate_movie`]: the bootstrap frame shape and the
/// resolved movie config the link consumes.
pub(crate) struct ValidatedMovie {
    pub(crate) bootstrap: ash_linker::FlexBootstrap,
    pub(crate) movie_config: ash_linker::FlexMovieConfig,
}

/// Pre-link movie validation shared by the full assemble and by
/// `--check`: CLI movie overrides, `[SWF(...)]` gates
/// (`PreLink.swfmetadata`, `PreLink.java:743-819`), settings and
/// bootstrap resolution, then RSL progress (`PreLink.java:2246`,
/// `:1209`). The movie link itself stays in [`assemble_movie`] only.
pub(crate) fn validate_movie(
    request: &MovieRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<ValidatedMovie, ExitCode> {
    let &MovieRequest {
        units,
        framework,
        extra,
        args,
        config,
        target,
        mime,
        text,
        rsl_links,
        rsl_configured,
        runtime_urls,
        ..
    } = request;
    let cli_movie = match framework::movie_overrides(args) {
        Ok(overrides) => overrides,
        Err(message) => {
            let block = DiagnosticBlock::lower_error(message).with_code(ReportedCode::Config);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Err(ExitCode::from(2));
        }
    };
    let swf_meta = movie::meta::probe_swf_meta(text);
    // Strict `[SWF(...)]` integers (`CouldNotParseNumber`, exit 1, no
    // output) surface before any settings layering.
    if let Some(block) = movie::meta::validate_swf_numbers(&swf_meta) {
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(records, &block);
        return Err(ExitCode::from(1));
    }
    // Strict `[SWF(backgroundColor=…)]` (`InvalidBackgroundColor`, exit 1
    // with the target as source — the reference logs it against the
    // compilation unit, so the absolute target leads the line).
    if let Some(raw) = movie::meta::validate_swf_background(&swf_meta) {
        let block = DiagnosticBlock::file_line(
            &absolute_target(target),
            ReportedSeverity::Error,
            format!("Invalid background color: {raw}"),
        )
        .with_code(ReportedCode::Validation);
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(records, &block);
        return Err(ExitCode::from(1));
    }
    let root_background = if mime == ash_resolve::mime::MXML {
        movie::meta::probe_mxml_root(text).and_then(|(_, background)| background)
    } else {
        None
    };
    let settings = movie::settings::resolve_movie_settings(
        &swf_meta,
        root_background.as_deref(),
        &cli_movie,
        extra,
    );
    let root_class = root_class_of(units, target);
    // FlexMovie bootstrap (`FlexMovie.buildFrames` loader recursion;
    // see `infer_bootstrap` for the shape rules).
    let root_loader = units
        .iter()
        .find(|unit| unit.is_root)
        .and_then(|unit| unit.loader_class.as_deref())
        .filter(|value| !value.is_empty());
    let bootstrap = movie::settings::infer_bootstrap(mime, text, &root_class, target, root_loader);
    // `flex-config.xml` ships swf-version 38; fall back to the default.
    let swf_version: u8 = config.swf_version.value.parse().unwrap_or(14);
    // `MetadataConfiguration`: config `<metadata>` defaults overlaid by the
    // `-metadata.*` / `-raw-metadata` command line (`-raw-metadata` wins).
    let metadata_payload = movie::metadata::MetadataConfig::resolve_payload(
        &extra.metadata,
        &cli_movie.metadata,
        &ash_linker::current_metadata_date(),
    );
    let movie_config = movie::link::movie_config(
        &settings,
        metadata_payload,
        swf_version,
        config.compiler.debug.value,
        config.compiler.advanced_telemetry.value,
        true,
    );
    // RSL progress (`PreLink.RequiredRsls` stdout lines, or the
    // loader-less `MissingFactoryClassInFrameMetadata` warning).
    if rsl_configured {
        emit_rsl_progress(
            framework,
            rsl_links,
            runtime_urls,
            bootstrap.loader_class.is_some(),
            target,
            stdout,
            stderr,
            records,
        );
    }
    Ok(ValidatedMovie {
        bootstrap,
        movie_config,
    })
}

/// Assemble the FlexMovie: [`validate_movie`], extra frame shells,
/// then the merged `frameN` `DoABC2` link (link failures exit 1).
pub(crate) fn assemble_movie(
    request: &MovieRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<Vec<u8>, ExitCode> {
    let &MovieRequest {
        units,
        framework,
        externs,
        args,
        config,
        target,
        frames,
        rsl_links,
        reachable,
        ..
    } = request;
    let ValidatedMovie {
        bootstrap,
        movie_config,
    } = validate_movie(request, stdout, stderr, records)?;
    // Strict `-frames.frame` shells from staging (config + CLI merged,
    // label-first, colon-folded): appended after the app frame like the
    // reference `configFrameInfoList`.
    let extra_frames: Vec<FrameEntry> = frames.to_vec();
    // Reference PostLink: each frame's ABCs merge into one `frameN` `DoABC2`
    // inside `link_movie`. Per-script naming stays open (see `movie`).
    // Stage 4 ABC passes run only on an explicit request (see
    // `optimizer_flags`): validation already rejected bad selections,
    // so a resolution error here simply means "not requested".
    let abc_optimizer = super::optimizer_flags::abc_optimizer_config(args)
        .ok()
        .flatten();
    match movie::link::link_movie_reported(movie::link::MovieLinkInputs {
        units,
        framework,
        externs,
        bootstrap: &bootstrap,
        extra_frames: &extra_frames,
        config: movie_config,
        debug: config.compiler.debug.value,
        optimize: config.compiler.optimize.value,
        optimizer: abc_optimizer,
        jobs: args.effective_jobs(),
        reachable,
        rsl_links,
        keep_metadata: config.compiler.keep_as3_metadata.value.clone(),
        registration_records: &[],
        defs_tags: Vec::new(),
    }) {
        Ok((bytes, optimize_reports)) => {
            for report in &optimize_reports {
                if let Some(warning) = super::optimizer_flags::unavailable_warning(report) {
                    let block = DiagnosticBlock::file_line(
                        &absolute_target(target),
                        ReportedSeverity::Warning,
                        warning,
                    )
                    .with_code(ReportedCode::Output);
                    let _ = writeln!(stderr, "{}", block.render());
                    collect_block(records, &block);
                }
            }
            Ok(movie::link::prepend_projector(
                bytes,
                args.dotted.projector.as_deref(),
            ))
        }
        Err(error) => {
            let block =
                DiagnosticBlock::file_line(target, ReportedSeverity::Error, error.to_string())
                    .with_code(ReportedCode::Link);
            let _ = writeln!(stderr, "{}", block.render());
            collect_block(records, &block);
            Err(ExitCode::from(1))
        }
    }
}
