//! Timeline §3 producer seam: an XFL package target is opened, lowered and
//! fed into the landed registration/defs consumer inputs. Non-XFL targets
//! never enter this path, so ordinary CLI behavior is unchanged.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::ExitCode;

use ash_driver::adapters::xfl;
use ash_resolve::abc_emit::EmitOptions;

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

/// `#RRGGBB` stage background (`DOMDocument` `backgroundColor`);
/// anything else keeps the linker default.
fn stage_background(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

/// Movie config with header-owned publish settings applied
/// (compression/version) and the document's own stage
/// (size, frame rate, background from `DOMDocument` attrs —
/// the FLA's authored stage, not linker defaults). Other
/// defaults untouched when unauthored. `None` reports + gates.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "document stage px/rate round before casting; canvas-bounded values"
)]
fn publish_movie_config(
    package: &ash_xfl::XflPackage,
    document: &ash_xfl::DomDocument,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<ash_linker::FlexMovieConfig> {
    let mut config = ash_linker::FlexMovieConfig::default();
    let stage = &document.stage;
    if stage.width.is_finite() && stage.width > 0.0 {
        config.width_px = stage.width.round() as u32;
    }
    if stage.height.is_finite() && stage.height > 0.0 {
        config.height_px = stage.height.round() as u32;
    }
    if stage.frame_rate.is_finite() && stage.frame_rate > 0.0 {
        config.frame_rate = stage.frame_rate as f32;
    }
    if let Some(background) = stage_background(&stage.background_color) {
        config.background = background;
    }
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            let Some(opts) = ash_xfl_compile::publish_header_options(&settings) else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: {}",
                    ash_xfl_compile::publish_settings_problem(&settings)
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
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
            None
        }
    }
}

/// Renumber every character id coherently (sprites dense from
/// the synthetic root id 101, displaced non-sprites above the
/// sprite range; document id 0 stays fixed) and rewrite every
/// reference through the same map. See `xfl_renumber`.
fn renumber_tag_ids(tags: &mut Vec<swf::Tag<'_>>) -> Option<HashMap<u16, u16>> {
    super::xfl_renumber::renumber_tags(tags)
}

/// Timeline emitter options: config debug/optimize/keep-metadata
/// plus authored publish overrides. AS3Strict authored wins
/// over the emitter default; OmitTraceActions authored wins
/// both ways (Animate strips trace only when set): true takes
/// the proven-global authored strip, false keeps trace calls
/// the Flex emitter default would drop by name. Absent keeps
/// today's emitter defaults.
fn timeline_emit_options(
    request: &CompileRequest<'_>,
    strict_override: Option<bool>,
    omit_trace_override: Option<bool>,
) -> EmitOptions {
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
    match omit_trace_override {
        Some(true) => {
            opts.omit_trace_statements = true;
            opts.omit_trace_authored = true;
        }
        Some(false) => {
            opts.omit_trace_statements = false;
        }
        None => {}
    }
    opts
}

/// Open an XFL package, lower its document, compile the
/// `scripts/*.as` closure (document/linkage classes) through
/// the normal driver, and link one movie: script units merge
/// into the primary ABC, generated timeline classes ride as
/// registration extras, linkage chars bind by `SymbolClass`.
#[expect(
    clippy::too_many_lines,
    reason = "xfl target lowering kept sequential: package, document, scripts closure, link"
)]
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
    let Some(strict_override) =
        super::xfl_publish::publish_strict_override(&package, target, stderr)
    else {
        return ExitCode::from(1);
    };
    // OmitTraceActions from the publish profile: authored
    // true enables the proven-global trace strip in timeline
    // generation, authored false keeps trace calls (below);
    // malformed authored text gates loudly here as in tag
    // lowering. Absent leaves today's emission untouched.
    let Some(omit_trace_override) =
        super::xfl_publish::publish_omit_trace_override(&package, target, stderr)
    else {
        return ExitCode::from(1);
    };
    let Some(optimize_override) = publish_optimize_override(&package, target, stderr) else {
        return ExitCode::from(1);
    };
    let opts = timeline_emit_options(request, strict_override, omit_trace_override);
    let (lowered, gate_reason) =
        xfl::lower_document_full_report(&document, &symbols, &package, &opts, None);
    let Some(lowered) = lowered else {
        match gate_reason {
            Some(reason) => {
                let _ = writeln!(stderr, "{target}: Error: {reason}");
            }
            None => {
                let _ = writeln!(stderr, "{target}: Error: unsupported XFL document");
            }
        }
        return ExitCode::from(1);
    };
    let mut tags = lowered.tags;
    let classes = lowered.classes;
    let authored_doc = lowered.authored_document_class.clone();

    // Java's generated ids are not stable across packages; renumber
    // every character id coherently (sprites dense from the synthetic
    // root id 101, all references rewritten identically; document
    // id 0 stays fixed). Overflow gates instead of colliding.
    let Some(remap) = renumber_tag_ids(&mut tags) else {
        let _ = writeln!(stderr, "{target}: Error: XFL character id space overflow");
        return ExitCode::from(1);
    };
    let mut all_records = ash_xfl_compile::registration_records(&tags, &classes);
    all_records.extend(ash_xfl_compile::linkage_records(&lowered.bindings));
    let records = ash_xfl_compile::remap_registration_records(&all_records, |id| {
        remap.get(&id).copied().unwrap_or(id)
    });

    // Scripts closure roots: authored document class first, then
    // every recorded linkage class (symbols, sounds, bitmaps).
    let mut script_roots: Vec<String> = Vec::new();
    if let Some(doc) = &authored_doc {
        script_roots.push(doc.clone());
    }
    for (class_name, _) in &lowered.bindings {
        if !script_roots.contains(class_name) {
            script_roots.push(class_name.clone());
        }
    }
    super::xfl_script_files::extend_with_all_scripts(&package, &mut script_roots);
    let compiled = if script_roots.is_empty() {
        None
    } else {
        match super::xfl_sources::compile_scripts(
            request,
            &package,
            &script_roots,
            authored_doc.as_deref(),
            strict_override,
            omit_trace_override,
            optimize_override,
            stdout,
            stderr,
        ) {
            Ok(compiled) => Some(compiled),
            Err(code) => return code,
        }
    };

    // Root class + timeline unit: authored DocumentClass roots
    // from the scripts closure; otherwise the generated
    // document timeline class (bare when scriptless).
    let mut records = records;
    let (root_class, timeline_unit) = if let Some(doc) = &authored_doc {
        (doc.clone(), None)
    } else if let Some((name, _, abc)) = classes.iter().find(|(_, id, _)| *id == 0) {
        (
            name.clone(),
            Some(ash_linker::LinkUnit::new(
                name,
                &[name.as_str()],
                abc.clone(),
                true,
            )),
        )
    } else {
        let pkg = package.document_package_name().to_string();
        let name = format!("{pkg}.MainTimeline");
        let request_timeline = ash_xfl_compile::TimelineRequest {
            identity: ash_xfl_compile::TimelineIdentity::Document(&pkg),
            frames: &[],
            instance_slots: &[],
        };
        let Some(abc) = xfl::timeline_generator(opts.clone())(&request_timeline) else {
            let _ = writeln!(
                stderr,
                "{target}: Error: XFL document has no timeline class"
            );
            return ExitCode::from(1);
        };
        // Bare scriptless documents still root on a generated
        // MainTimeline (Flash publishes the empty timeline class).
        let unit = ash_linker::LinkUnit::new(&name, &[name.as_str()], abc.clone(), true);
        records.push(ash_xfl_compile::RegistrationRecord::Document(
            ash_xfl_compile::DocumentRegistration {
                class_name: name.clone(),
                char_id: 0,
                abc,
            },
        ));
        (name, Some(unit))
    };
    let (mut units, framework, externs, mut reachable) = match compiled {
        Some(scripts) => (
            scripts.units,
            scripts.framework,
            scripts.externs,
            scripts.reachable,
        ),
        None => (Vec::new(), Vec::new(), HashSet::new(), HashSet::new()),
    };
    if let Some(timeline) = timeline_unit {
        reachable.insert(root_class.clone());
        units.push(timeline);
    }
    // Header-owned publish settings (compression/version)
    // derive from the package profile onto the movie config;
    // malformed authored values gate loudly here as in
    // tag lowering.
    let Some(movie_config) = publish_movie_config(&package, &document, target, stderr) else {
        return ExitCode::from(1);
    };
    // `--check`: package open + document lowering and the
    // scripts closure above already produced this path's
    // diagnostics; skip the movie link, the SWF write and
    // the progress line.
    if request.args.is_check_mode() {
        return ExitCode::SUCCESS;
    }
    let bootstrap = ash_linker::FlexBootstrap::single_frame(&root_class);
    let bytes =
        match super::super::movie::link::link_movie(super::super::movie::link::MovieLinkInputs {
            units: &units,
            framework: &framework,
            externs: &externs,
            bootstrap: &bootstrap,
            extra_frames: &[],
            config: movie_config,
            debug: request.config.compiler.debug.value,
            optimize: optimize_override.unwrap_or(request.config.compiler.optimize.value),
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
    if let Err(error) = crate::compile_api::write_primary(
        request.sink,
        Path::new(&output),
        &bytes,
        crate::compile_api::ArtifactKind::Swf,
    ) {
        let _ = writeln!(stderr, "Error: cannot write '{output}': {error}");
        return ExitCode::from(1);
    }
    let _ = writeln!(stdout, "{output} ({} bytes)", bytes.len());
    ExitCode::SUCCESS
}

/// Authored AS3Optimize override from the publish profile:
/// outer `None` = already-reported gate; inner `None` =
/// unauthored (caller keeps its optimizer selection).
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
fn publish_optimize_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(opt) = ash_xfl_compile::publish_as3_optimize(&settings) {
                Some(opt)
            } else {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: {}",
                    ash_xfl_compile::publish_settings_problem(&settings)
                );
                None
            }
        }
        Ok(None) => Some(None),
        Err(error) => {
            let _ = writeln!(stderr, "{target}: Error: {error}");
            None
        }
    }
}
