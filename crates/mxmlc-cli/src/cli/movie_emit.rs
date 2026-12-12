//! Movie emit phase: link units, externs and FlexMovie settings into the
//! output SWF bytes.
//!
//! Extracted from [`super::assemble::link_and_write`] along phase seams
//! so each file stays under the layout cap; behavior is unchanged.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use flex_config::FlexConfig;

use super::args::Args;
use super::drive::Driven;
use super::framework;
use crate::movie;

/// Link units from the driven input: driver units become linker units
/// (root = the target's own source). Compiled-unit ABCs are the driver's
/// real `generate`-phase bytes (`CompilationUnit::bytes`); units without
/// bytes (should not happen — `generate` errors first) fall back to the
/// minimal stub so one bad unit cannot break the link.
pub(crate) fn link_units(
    driven: &Driven,
    target: &str,
    mime: &str,
) -> Result<Vec<flex_linker::LinkUnit>, String> {
    // Compiled-unit ABC payloads are the driver's real output (the `abc`
    // encoder plugs into `generate` and the bytes flow here); framework
    // classes link their real `library.swf` ABCs (dependency closure over
    // the SWC context, prereq-ordered like the `SimpleMovie`/`FlexMovie`
    // frame export), merged per frame like `PostLink` (see the `movie`
    // module).
    let root_name = flex_compiler_core::Source::file(target, mime).name;
    driven
        .link_input
        .units
        .iter()
        .map(|unit| {
            Ok(flex_linker::LinkUnit {
                name: unit.source_name.clone(),
                definitions: unit.definitions.clone(),
                inherits: Vec::new(),
                references: unit.dependencies.clone(),
                abc: unit
                    .bytes
                    .clone()
                    .unwrap_or_else(flex_linker::minimal_abc_bytes),
                is_root: unit.source_name == root_name,
                embeds: unit_embeds(unit)?,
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
            flex_linker::EmbedAsset::new(
                &asset.class_name,
                flex_linker::AssetKind::Fxg {
                    images: asset
                        .images
                        .iter()
                        .map(|image| (image.source.clone(), image.bytes.clone()))
                        .collect(),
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
        // The reference keeps these in a `HashMap` keyed by asset class, so
        // the tags come out in Java bucket order, not declaration order.
        let keys: Vec<String> = resolved.iter().map(|a| a.class_name.clone()).collect();
        assets.extend(
            flex_linker::symbol_class_order(&keys)
                .into_iter()
                .map(|i| resolved[i].clone()),
        );
    }
    Ok(assets)
}

/// RSL progress lines for the movie: `Required RSLs:` plus one line per
/// used runtime URL when a loader frame exists, else the loader-less
/// warning. Extracted from [`assemble_movie`] so the emit stays under the
/// layout cap; behavior is unchanged.
#[allow(
    clippy::too_many_arguments,
    reason = "RSL fork needs framework, links, urls, loader state and both streams; a request struct would churn every caller"
)]
fn emit_rsl_progress(
    framework: &[flex_linker::FrameworkScript],
    rsl_links: &[flex_linker::RslLink],
    runtime_urls: &[String],
    has_loader: bool,
    target: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) {
    if !has_loader {
        let display = absolute_target(target);
        let _ = writeln!(
            stderr,
            "{display}: Warning: {}",
            crate::staging::validate::MISSING_FACTORY_CLASS_WARNING
        );
        return;
    }
    let _ = writeln!(stdout, "Required RSLs:");
    let contributing: std::collections::HashSet<&str> = framework
        .iter()
        .map(|script| {
            std::path::Path::new(&script.swc_location)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&script.swc_location)
        })
        .collect();
    let used: Vec<flex_linker::RslLink> = rsl_links
        .iter()
        .filter(|link| {
            std::path::Path::new(&link.swc)
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|base| contributing.contains(base))
        })
        .cloned()
        .collect();
    for line in crate::staging::validate::required_rsl_lines(&used) {
        let _ = writeln!(stdout, "{line}");
    }
    for url in runtime_urls {
        let _ = writeln!(stdout, "    {url}");
    }
}

/// Absolute display form of the target (the reference logs per-source
/// diagnostics against `mainUnit.getSource()`, which is absolute).
fn absolute_target(target: &str) -> String {
    let path = Path::new(target);
    if path.is_absolute() {
        return target.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path).to_string_lossy().into_owned(),
        Err(_) => target.to_string(),
    }
}
/// In-set definitions (framework→unit edges resolve like Java's shared
/// `LinkState`; the version stamp never counts as linkable surface).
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

/// Externs for the link: everything that survived diagnostics is either
/// in-set, linked from a framework SWC, or an extern the SWC/player
/// context owns — plus the closure-computed extern-linkage defs.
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

/// One movie-assembly request: everything `assemble_movie` needs beyond
/// the already-resolved units/externs (keeps the parameter list small).
pub(crate) struct MovieRequest<'a> {
    pub units: &'a [flex_linker::LinkUnit],
    pub framework: &'a [flex_linker::FrameworkScript],
    pub externs: &'a HashSet<String>,
    pub extra: &'a crate::staging::ExtraConfig,
    pub args: &'a Args,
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

/// Root class for bootstrap inference: the root unit's first definition,
/// else the target file stem.
fn root_class_of(units: &[flex_linker::LinkUnit], target: &str) -> String {
    units
        .iter()
        .find(|unit| unit.is_root)
        .and_then(|unit| unit.definitions.first())
        .cloned()
        .unwrap_or_else(|| {
            Path::new(target)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Main")
                .to_string()
        })
}

/// Assemble the FlexMovie: settings (`[SWF(...)]` source metadata > CLI
/// flags > config file > baked defaults, mirroring `PreLink.swfmetadata`
/// + the `SimpleMovie` ctor reads), bootstrap, extra frame shells, then
///   the merged `frameN` `DoABC2` link. Invalid CLI values are config
///   errors (exit 2); link failures are exit 1.
pub(crate) fn assemble_movie(
    request: &MovieRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Vec<u8>, ExitCode> {
    let &MovieRequest {
        units,
        framework,
        externs,
        extra,
        args,
        config,
        target,
        mime,
        text,
        frames,
        rsl_links,
        rsl_configured,
        runtime_urls,
        reachable,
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
    // FlexMovie bootstrap: Flex applications (MXML `Application` roots)
    // and CSS style modules get the two-frame loader/app layout, like the
    // `FlexMovie.prelink` loader chain; everything else links single-frame.
    let bootstrap = movie::settings::infer_bootstrap(mime, text, &root_class, target);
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
    // Strict `-frames.frame` shells from staging (config + CLI merged,
    // label-first, colon-folded): appended after the app frame like the
    // reference `configFrameInfoList`.
    let extra_frames: Vec<crate::staging::FrameEntry> = frames.to_vec();
    // RSL progress (`PreLink.RequiredRsls` + `RequiredRslUrl…` info lines →
    // stdout) when a loader frame carries the runtime list; without a
    // loader the list has nowhere to live, so the reference warns
    // (`MissingFactoryClassInFrameMetadata`, `{target}: Warning: …`) and
    // links statically. Static RSLs log the header without URL lines.
    // Unused RSLs are pruned from the runtime list (`remove-unused-rsls`
    // defaults to true); bare `-runtime-shared-libraries` URLs always
    // print (no SWC to be unused).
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
    // Reference PostLink: each frame's ABCs merge into one `frameN` `DoABC2`
    // (both strip metadata unless kept, and debugging unless `-compiler.debug`) —
    // the merge runs inside `link_movie`. Per-script naming stays open (see `movie`).
    match movie::link::link_movie(movie::link::MovieLinkInputs {
        units,
        framework,
        externs,
        bootstrap: &bootstrap,
        extra_frames: &extra_frames,
        config: movie_config,
        debug: config.compiler.debug.value,
        reachable,
        rsl_links,
        keep_metadata: config.compiler.keep_as3_metadata.value.clone(),
    }) {
        Ok(bytes) => Ok(movie::link::prepend_projector(
            bytes,
            args.swc.dotted.projector.as_deref(),
        )),
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
            Err(ExitCode::from(1))
        }
    }
}
