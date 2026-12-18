//! Timeline §3 producer seam: an XFL package target is opened, lowered and
//! fed into the landed registration/defs consumer inputs. Non-XFL targets
//! never enter this path, so ordinary CLI behavior is unchanged.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::ExitCode;

use flex_compiler_core::abc_emit::EmitOptions;
use flex_compiler_core::adapters::xfl;

use super::compile::{CompileRequest, derived_output};

/// `.xfl`/`.fla` archives and loose package directories carrying a
/// `DOMDocument.xml` are XFL targets. Everything else keeps the reference
/// `Unsupported file type` rejection.
pub(crate) fn is_xfl_target(target: &str) -> bool {
    let path = Path::new(target);
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("xfl" | "fla") => true,
        _ => path.is_dir() && path.join("DOMDocument.xml").is_file(),
    }
}

/// Movie config with header-owned publish settings applied
/// (compression/version); defaults untouched when the
/// profile does not author them. `None` reports + gates.
fn publish_movie_config(
    package: &xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<flex_linker::FlexMovieConfig> {
    let mut config = flex_linker::FlexMovieConfig::default();
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            let Some(opts) = flex_media::publish_header_options(&settings) else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: unsupported publish header settings"
                );
                return None;
            };
            if let Some(compress) = opts.compress {
                config.compress = compress;
            }
            config.lzma = opts.lzma;
            if let Some(version) = opts.version {
                config.swf_version = version;
            }
            Some(config)
        }
        Ok(None) => Some(config),
        Err(_) => {
            let _ = writeln!(stderr, "{target}: Error: unsupported XFL document");
            None
        }
    }
}

/// Remap every symbol's `DefineSprite` id in place, from
/// the synthetic root id 101 (document id 0 stays fixed).
fn remap_sprite_ids(tags: &mut Vec<swf::Tag<'_>>) -> HashMap<u16, u16> {
    let mut remap = HashMap::new();
    for (index, id) in flex_media::defined_sprite_ids(tags).into_iter().enumerate() {
        remap.insert(id, 101 + u16::try_from(index).unwrap_or(u16::MAX));
    }
    for tag in tags {
        if let swf::Tag::DefineSprite(sprite) = tag
            && let Some(new_id) = remap.get(&sprite.id)
        {
            sprite.id = *new_id;
        }
    }
    remap
}

/// Authored AS3Strict override from the publish profile:
/// outer `None` = already-reported gate; inner `None` =
/// unauthored (caller keeps its strict setting).
#[allow(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
fn publish_strict_override(
    package: &xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(strict) = flex_media::publish_as3_strict(&settings) {
                Some(strict)
            } else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: unsupported publish header settings"
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(_) => {
            let _ = writeln!(stderr, "{target}: Error: unsupported XFL document");
            None
        }
    }
}

/// Authored OmitTraceActions override from the publish
/// profile: outer `None` = already-reported gate; inner
/// `None` = unauthored (caller keeps today's omission).
#[allow(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
fn publish_omit_trace_override(
    package: &xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(omit) = flex_media::publish_omit_trace(&settings) {
                Some(omit)
            } else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: unsupported publish header settings"
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(_) => {
            let _ = writeln!(stderr, "{target}: Error: unsupported XFL document");
            None
        }
    }
}

/// Open an XFL package, lower its document and hand the symbol/document
/// registration records plus staged `DefineSprite` defs to the timeline
/// consumer. The document ABC becomes the single app frame's primary ABC;
/// symbol timelines stay unmerged `DoAbc2` extras.
pub(crate) fn compile_xfl_target(
    request: &CompileRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let target = request.target;
    // Symbol resolution runs on the caller's worker pool count
    // (pool-only rule: absent `--jobs` is a pool of one, never a
    // caller-thread loop or an unbounded default pool).
    let (package, document, symbols) =
        match xfl::open_package_with_jobs(Path::new(target), request.args.effective_jobs()) {
            Ok(opened) => opened,
            Err(error) => {
                let _ = writeln!(stderr, "{target}: Error: {error}");
                return ExitCode::from(1);
            }
        };
    // AS3Strict from the publish profile overrides the
    // emitter strict default when authored (malformed
    // authored text gates loudly here as in tag lowering).
    let Some(strict_override) = publish_strict_override(&package, target, stderr) else {
        return ExitCode::from(1);
    };
    // OmitTraceActions from the publish profile: authored
    // true enables the proven-global trace strip in timeline
    // generation (malformed authored text gates loudly here
    // as in tag lowering); absent/false leave today's
    // emission untouched.
    let Some(omit_trace_override) = publish_omit_trace_override(&package, target, stderr) else {
        return ExitCode::from(1);
    };
    let mut opts = EmitOptions {
        debug: request.config.compiler.debug.value,
        // `MetaDataEvaluator(debug, !optimize)` (`As3Compiler.java:678-679`).
        go_to_file: !request.config.compiler.optimize.value,
        keep_embed_metadata: request
            .config
            .compiler
            .keep_as3_metadata
            .value
            .iter()
            .any(|name| name == "Embed"),
        ..EmitOptions::default()
    };
    if let Some(strict) = strict_override {
        opts.strict = strict;
    }
    if omit_trace_override == Some(true) {
        opts.omit_trace_statements = true;
        opts.omit_trace_authored = true;
    }
    let Some((mut tags, classes)) = xfl::lower_document(&document, &symbols, &package, &opts, None)
    else {
        let _ = writeln!(stderr, "{target}: Error: unsupported XFL document");
        return ExitCode::from(1);
    };
    let Some((document_class, _, document_abc)) = classes.iter().find(|(_, id, _)| *id == 0) else {
        let _ = writeln!(
            stderr,
            "{target}: Error: XFL document has no timeline class"
        );
        return ExitCode::from(1);
    };

    // Java's generated ids are not stable across packages; remap every
    // symbol's `DefineSprite` id and its registration record identically,
    // starting at the synthetic root id 101 (document id 0 stays fixed).
    let remap = remap_sprite_ids(&mut tags);
    let records = flex_media::remap_registration_records(
        &flex_media::registration_records(&tags, &classes),
        |id| remap.get(&id).copied().unwrap_or(id),
    );

    let units = vec![flex_linker::LinkUnit::new(
        document_class,
        &[document_class.as_str()],
        document_abc.clone(),
        true,
    )];
    let reachable: HashSet<String> = units
        .iter()
        .flat_map(|unit| unit.definitions.iter().cloned())
        .collect();
    // Header-owned publish settings (compression/version)
    // derive from the package profile onto the movie config;
    // malformed authored values gate loudly here as in
    // tag lowering.
    let Some(movie_config) = publish_movie_config(&package, target, stderr) else {
        return ExitCode::from(1);
    };
    // `--check`: package open + document lowering above already
    // produced this path's diagnostics; skip the movie link, the SWF
    // write and the progress line.
    if request.args.is_check_mode() {
        return ExitCode::SUCCESS;
    }
    let externs = HashSet::new();
    let bootstrap = flex_linker::FlexBootstrap::single_frame(document_class);
    let bytes =
        match super::super::movie::link::link_movie(super::super::movie::link::MovieLinkInputs {
            units: &units,
            framework: &[],
            externs: &externs,
            bootstrap: &bootstrap,
            extra_frames: &[],
            config: movie_config,
            debug: request.config.compiler.debug.value,
            optimize: request.config.compiler.optimize.value,
            optimizer: None,
            jobs: request.args.effective_jobs(),
            reachable: &reachable,
            rsl_links: &[],
            keep_metadata: request.config.compiler.keep_as3_metadata.value.clone(),
            registration_records: &records,
            defs_tags: tags,
        }) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = writeln!(stderr, "{target}: Error: {error}");
                return ExitCode::from(1);
            }
        };
    let output = derived_output(request);
    if let Err(error) = std::fs::write(&output, &bytes) {
        let _ = writeln!(stderr, "Error: cannot write '{output}': {error}");
        return ExitCode::from(1);
    }
    let _ = writeln!(stdout, "{output} ({} bytes)", bytes.len());
    ExitCode::SUCCESS
}
