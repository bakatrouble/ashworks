//! Movie emit phase: link units, externs and FlexMovie settings into
//! the output SWF bytes (extracted from `assemble::link_and_write`).

use super::movie_progress::{absolute_target, emit_rsl_progress};
use super::root_class::root_class_of;
use std::collections::HashSet;
use std::process::ExitCode;

use flex_config::FlexConfig;

use super::config_args::mxmlc_args::MxmlcArgs;
use super::drive::Driven;
use super::framework;
use crate::movie;

/// Link units from the driven input (root = the target's own source);
/// ABCs are the driver's real `generate` bytes (stub fallback).
pub(crate) fn link_units(
    driven: &Driven,
    target: &str,
    mime: &str,
) -> Result<Vec<flex_linker::LinkUnit>, String> {
    // Compiled-unit ABC payloads are the driver's real `generate` output;
    // framework classes link their real `library.swf` ABCs (dependency
    // closure over the SWC context, prereq-ordered like the
    // `SimpleMovie`/`FlexMovie` frame export), merged per frame like
    // `PostLink` (see the `movie` module).
    let root_name = flex_compiler_core::Source::file(target, mime).name;
    driven
        .link_input
        .units
        .iter()
        .map(|unit| {
            Ok(flex_linker::LinkUnit {
                name: unit.source_name.clone(),
                definitions: unit.definitions.clone(),
                // Java `CompilationUnit.inheritance` → `CULinkable` `pre`.
                inherits: unit
                    .dependencies
                    .iter()
                    .zip(unit.dependency_kinds.iter())
                    .filter(|(_, kinds)| kinds.contains('i'))
                    .map(|(dep, _)| dep.clone())
                    .collect(),
                references: unit.dependencies.clone(),
                dep_kinds: unit.dependency_kinds.clone(),
                abc: unit
                    .bytes
                    .clone()
                    .unwrap_or_else(flex_linker::minimal_abc_bytes),
                is_root: unit.source_name == root_name,
                embeds: unit_embeds(unit)?,
                extra_classes: unit.extra_classes.clone(),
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
                resource_bundles: unit.resource_bundles.clone(),
            })
        })
        .collect()
}

/// A unit's movie assets as linker assets: the FXG view it registers
/// (transcoded in the linker) and its `[Embed]` declarations, routed by MIME
/// relative to the unit's own source directory (`EmbedUtil.transcode`).
fn unit_embeds(
    unit: &flex_compiler_core::CompilationUnit,
) -> Result<Vec<flex_linker::EmbedAsset>, String> {
    let mut assets: Vec<flex_linker::EmbedAsset> = unit
        .assets
        .iter()
        .filter(|asset| asset.mime == flex_compiler_core::mime::FXG)
        .map(|asset| {
            // RichText wrapper classes ride `embed_classes`; the linker
            // binds each to its text sprite.
            let embed_pairs: Vec<(String, String)> = unit
                .embed_classes
                .iter()
                .map(|c| (c.qname.clone(), c.code.clone()))
                .collect();
            let text_wrappers =
                flex_linker::fxg_text_wrapper_names(&embed_pairs, &asset.class_name);
            flex_linker::EmbedAsset::new(
                &asset.class_name,
                flex_linker::AssetKind::Fxg {
                    images: asset
                        .images
                        .iter()
                        .map(|image| (image.source.clone(), image.bytes.clone()))
                        .collect(),
                    text_wrappers,
                },
                asset.bytes.clone(),
            )
        })
        .collect();
    if !unit.embeds.is_empty() {
        let base = std::path::Path::new(&unit.source_name)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let specs: Vec<flex_linker::EmbedSpec> = unit
            .embeds
            .iter()
            .map(|embed| flex_linker::EmbedSpec {
                class_name: embed.class_name.clone(),
                args: embed.args.clone(),
                positional: Vec::new(),
            })
            .collect();
        let resolved =
            flex_linker::collect_embed_assets(base, &specs).map_err(|err| err.to_string())?;
        // Reference `Assets` walk order, not declaration order (see
        // `unit_embeds::order_unit_embeds`).
        assets.extend(super::unit_embeds::order_unit_embeds(&resolved));
    }
    Ok(assets)
}

/// In-set definitions (Java shared `LinkState`; no version stamp).
pub(crate) fn local_definitions(units: &[flex_linker::LinkUnit]) -> HashSet<String> {
    let mut local_defs: HashSet<String> = HashSet::new();
    for unit in units {
        if flex_linker::is_version_stamp(&unit.name, &unit.definitions) {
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
        let imports: Vec<&str> = input_unit
            .dependencies
            .iter()
            .map(String::as_str)
            .filter(|dep| dep.contains('.') || dep.contains(':'))
            .collect();
        for reference in &input_unit.dependencies {
            if framework_linked.contains(reference.as_str()) {
                continue;
            }
            if framework::dep_satisfied(
                reference,
                &imports,
                &driven.symbols,
                &driven.link_input.units,
            ) {
                externs.insert(reference.clone());
            }
        }
    }
    externs
}

/// One movie-assembly request (keeps the parameter list small).
pub(crate) struct MovieRequest<'a> {
    pub units: &'a [flex_linker::LinkUnit],
    pub framework: &'a [flex_linker::FrameworkScript],
    pub externs: &'a HashSet<String>,
    pub extra: &'a crate::staging::ExtraConfig,
    pub args: &'a MxmlcArgs,
    pub config: &'a FlexConfig,
    pub target: &'a str,
    pub mime: &'a str,
    pub text: &'a str,
    /// Strict `-frames.frame` entries (config + CLI merged in staging).
    pub frames: &'a [crate::staging::FrameEntry],
    /// Dynamic RSL link entries (empty when statically linked).
    pub rsl_links: &'a [flex_linker::RslLink],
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
    pub(crate) bootstrap: flex_linker::FlexBootstrap,
    pub(crate) movie_config: flex_linker::FlexMovieConfig,
}

/// Pre-link movie validation shared by the full assemble and by
/// `--check`: CLI movie overrides, `[SWF(...)]` gates
/// (`PreLink.swfmetadata`, `PreLink.java:743-819`), settings and
/// bootstrap resolution, then RSL progress (`PreLink.java:2246`,
/// `:1209`). The movie link itself stays in [`assemble_movie`] only.
#[allow(
    clippy::too_many_lines,
    reason = "linear validation sequence in reference order (overrides → SWF meta → settings → bootstrap → RSL progress)"
)]
pub(crate) fn validate_movie(
    request: &MovieRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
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
            let _ = writeln!(stderr, "error: {message}");
            return Err(ExitCode::from(2));
        }
    };
    let swf_meta = movie::meta::probe_swf_meta(text);
    // Strict `[SWF(...)]` integers (`CouldNotParseNumber`, exit 1, no
    // output) surface before any settings layering.
    if let Some(line) = movie::meta::validate_swf_numbers(&swf_meta) {
        let _ = writeln!(stderr, "{line}");
        return Err(ExitCode::from(1));
    }
    // Strict `[SWF(backgroundColor=…)]` (`InvalidBackgroundColor`, exit 1
    // with the target as source — the reference logs it against the
    // compilation unit, so the absolute target leads the line).
    if let Some(raw) = movie::meta::validate_swf_background(&swf_meta) {
        let _ = writeln!(
            stderr,
            "{}: Error: Invalid background color: {raw}",
            absolute_target(target)
        );
        return Err(ExitCode::from(1));
    }
    let root_background = if mime == flex_compiler_core::mime::MXML {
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
    // `flex-config.xml` ships swf-version 38; fall back to the spike default.
    let swf_version: u8 = config.swf_version.value.parse().unwrap_or(14);
    // `MetadataConfiguration`: config `<metadata>` defaults overlaid by the
    // `-metadata.*` / `-raw-metadata` command line (`-raw-metadata` wins).
    let metadata_payload = movie::metadata::MetadataConfig::resolve_payload(
        &extra.metadata,
        &cli_movie.metadata,
        &flex_linker::current_metadata_date(),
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
        );
    }
    Ok(ValidatedMovie {
        bootstrap,
        movie_config,
    })
}

/// Assemble the FlexMovie: [`validate_movie`], extra frame shells,
/// then the merged `frameN` `DoABC2` link (link failures exit 1).
#[allow(
    clippy::too_many_lines,
    reason = "linear assembly pipeline (validate → extra frames → link) with early exits in reference order"
)]
pub(crate) fn assemble_movie(
    request: &MovieRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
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
    } = validate_movie(request, stdout, stderr)?;
    // Strict `-frames.frame` shells from staging (config + CLI merged,
    // label-first, colon-folded): appended after the app frame like the
    // reference `configFrameInfoList`.
    let extra_frames: Vec<crate::staging::FrameEntry> = frames.to_vec();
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
                    let _ = writeln!(stderr, "{}: Warning: {warning}", absolute_target(target));
                }
            }
            Ok(movie::link::prepend_projector(
                bytes,
                args.dotted.projector.as_deref(),
            ))
        }
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
            Err(ExitCode::from(1))
        }
    }
}
