//! Compile staging: config extras, source path, manifests, extra roots,
//! theme staging, and SWC-side loading (framework seeding + link inputs).
//!
//! Mirrors `Mxmlc` source-path setup plus blocker-7 staging; pure
//! preparation — the driver runs in [`super::drive`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_driver::Benchmark;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{ReportedCode, ReportedSeverity, Source, SymbolTable};

use super::diagnostics;
use super::driver_typed::collect_block;
use super::framework;
use super::stage_roots::{build_source_path, check_package_rule, sort_theme_roots};
use super::validate_stage::{benchmark_finish_stage, benchmark_load_start, benchmark_loaded};
use crate::mxmlc::staging;

pub(crate) use super::stage_roots::Staged;
use ash_config::compat::wire::{resolve_frames, resolve_rsls};

/// Stage everything the driver and linker need (early exits mirror
/// the single-file pipeline: package rule → 1, missing theme → 2).
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "single staging pipeline mirroring sequential FileConfigurator passes; splitting would scatter early-exit order"
)]
pub(crate) fn stage_inputs(
    request: &super::compile::CompileRequest<'_>,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    bench: &mut dyn Benchmark,
) -> Result<Staged, ExitCode> {
    let target = request.target;
    let config = request.config;
    let tokens = request.tokens;
    let args = request.args;
    // Short group aliases keep staging calls on single lines.
    let paths = &args.paths;
    let swc_rsl = &args.swc_rsl;
    let config_texts = request.config_texts;
    let Some(mime) = diagnostics::mime_for_target(target) else {
        let shown = super::all_warnings::absolutize(target);
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            format!("Unsupported file type: {shown}"),
        )
        .with_code(ReportedCode::UnsupportedFile);
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(request.records, &block);
        return Err(ExitCode::from(1));
    };
    let text_refs: Vec<&str> = config_texts.iter().map(String::as_str).collect();
    // Multi-target parses config extras once; legacy mode parses per compile.
    let parse_extra = || {
        staging::config::parse_extra_config_files(
            &text_refs
                .iter()
                .zip(request.config_paths.iter())
                .map(|(text, path)| (*text, Some(path.as_str())))
                .collect::<Vec<_>>(),
        )
    };
    let extra = match &request.shared {
        Some(shared) => super::shared_loads::lock_shared(shared).extra_config(parse_extra),
        None => parse_extra(),
    };
    // Effective locales: CLI `-locale` wins, else config `<locale>`.
    let locales = config.compiler.locale.value.clone();
    // Compat option errors surface before any compile work (exit 1).
    let cli_rsl_errors =
        staging::validate::validate_rsl_cli_errors(&swc_rsl.runtime_shared_library_path);
    let (_, cfg_rsl_errors) = resolve_rsls(&text_refs, &[]);
    if !cli_rsl_errors.is_empty() || !cfg_rsl_errors.is_empty() {
        diagnostics::emit_compat_errors(&cli_rsl_errors, stderr, request.records);
        diagnostics::emit_compat_errors(&cfg_rsl_errors, stderr, request.records);
        return Err(ExitCode::from(6)); // sentinel: caller prints StartMessage
    }
    let cli_rsl_values = swc_rsl.runtime_shared_library_path.clone();
    let static_link = match swc_rsl.static_link_rsl {
        Some(v) => v,
        None if !cli_rsl_values.is_empty() => false,
        None => extra.static_link_rsl,
    };
    // Config-file RSLs never reach the runtime list (static default
    // drops them at parse); the runtime fork is CLI-only.
    let rsl_requested = !cli_rsl_values.is_empty();
    let dynamic_rsl = !static_link && rsl_requested;
    // Dynamic RSL link entries + digest verification (stage time).
    let rsl_groups = framework::parse_cli_rsls(&cli_rsl_values);
    // Unreadable RSL SWCs fail like `SwcNotLoaded` + `FilesNotRead`.
    if dynamic_rsl
        && let Some(line) = super::validate_stage::check_rsl_loadable(&rsl_groups, &tokens.flexlib)
    {
        let _ = write!(stderr, "{}", line.render());
        collect_block(request.records, &line);
        return Err(ExitCode::from(1));
    }
    let (rsl_links, digest_failures) = if dynamic_rsl {
        staging::validate::dynamic_rsl_links(&rsl_groups, &tokens.flexlib)
    } else {
        (Vec::new(), Vec::new())
    };
    let loaderless =
        mime == ash_resolve::mime::AS && swc_rsl.frames_frame.is_empty() && extra.frames.is_empty();
    let explicit_dynamic = swc_rsl.static_link_rsl == Some(false);
    let digest_fatal = !digest_failures.is_empty()
        && (!loaderless
            || explicit_dynamic
            || digest_failures.iter().any(|failure| {
                super::stage_rsl::rsl_referenced(&failure.swc, &tokens.flexlib, text)
            }));
    if digest_fatal {
        for failure in &digest_failures {
            let block = DiagnosticBlock::file_line(target, ReportedSeverity::Error, failure.body())
                .with_code(ReportedCode::PreLink);
            let _ = writeln!(stderr, "{}", block.render());
            collect_block(request.records, &block);
        }
        return Err(ExitCode::from(1));
    }
    // Services destinations without channels fail with one clean line.
    if let Some(line) = super::validate_stage::check_services_content(&paths.compiler_services) {
        let _ = write!(stderr, "{}", line.render());
        collect_block(request.records, &line);
        return Err(ExitCode::from(1));
    }
    let dynamic_rsl_swcs = if dynamic_rsl {
        framework::rsl_swc_paths(&rsl_groups, &tokens.flexlib)
    } else {
        Vec::new()
    };
    // Strict frames: label-first + colon-folded, config + CLI merged
    // (`BadFrameParameters` exit 1, like `FramesConfiguration.cfgFrame`).
    let (strict_frames, frame_errors) = resolve_frames(&text_refs, &swc_rsl.frames_frame);
    if !frame_errors.is_empty() {
        diagnostics::emit_compat_errors(&frame_errors, stderr, request.records);
        return Err(ExitCode::from(6)); // sentinel: caller prints StartMessage
    }
    let frames: Vec<staging::FrameEntry> = strict_frames
        .into_iter()
        .map(|frame| staging::FrameEntry {
            label: frame.label,
            classes: frame.classes,
        })
        .collect();

    check_package_rule(target, mime, text, stderr, request.records)?;
    let mut pending_warnings: Vec<String> = Vec::new();
    let mut symbols = SymbolTable::default();

    // AS3 semantic probe errors surface here in reference shape (exit ==
    // `Error:` count), so a driver abort can never mask them.
    if mime == ash_resolve::mime::AS {
        let probe =
            super::validate_stage::as3_semantic_probe(target, text, config.compiler.strict.value);
        if !probe.is_empty() {
            // Reference ASC blocks are blank-line separated.
            let (body, records) = join_blocks(&probe);
            let _ = write!(stderr, "{body}");
            if let Some(collector) = request.records {
                collector.extend(records);
            }
            return Err(ExitCode::from(u8::try_from(probe.len()).unwrap_or(u8::MAX)));
        }
        // Warning blocks (lint + bindable + deprecation + alias) gated by
        // the `-warnings` master switch in the caller-visible config.
        // Buffered until the driver compile succeeds: the reference
        // Lint pass never runs on an errored unit
        // (`As3Compiler.java:792-811`).
        if config.compiler.warnings.value {
            pending_warnings.extend(super::all_warnings::as3_all_warnings(
                target,
                text,
                config.compiler.show_actionscript_warnings.value,
                config.compiler.show_binding_warnings.value,
                &swc_rsl.includes,
                request.records,
            ));
        }
    }

    let source_path = build_source_path(
        target,
        args,
        &extra,
        tokens,
        &locales,
        config.compiler.allow_source_path_overlap.value,
    );

    // Overlap warnings surface via the driver (`CompilerAPI.java:1449-1452`).
    // Namespace manifests via `flex-config` accumulation (`CannotOpen` errors).
    let (manifests, ns_errors) = match &request.shared {
        Some(shared) => super::shared_loads::lock_shared(shared).manifests(|| {
            staging::paths::load_manifests_strict(&text_refs, &paths.namespace, &tokens.flexlib)
        }),
        None => {
            staging::paths::load_manifests_strict(&text_refs, &paths.namespace, &tokens.flexlib)
        }
    };
    if !ns_errors.is_empty() {
        diagnostics::emit_compat_errors(&ns_errors, stderr, request.records);
        return Err(ExitCode::from(1));
    }

    // Extra roots: MXML siblings + themes + `.properties` bundles.
    let mut roots = vec![Source::file(target, mime)];
    if mime == ash_resolve::mime::MXML {
        roots.extend(staging::paths::stage_mxml_components(
            text,
            &source_path,
            &manifests,
        ));
    }
    // `-includes` classes stage as roots before the sibling pull,
    // so references from included units pull too.
    staging::pull::stage_include_sources(&mut roots, &swc_rsl.includes, &source_path);
    // Source-path sibling pull (`SourceList` half of
    // `resolveInheritance`): unprovided syntactic references become roots.
    roots.extend(staging::pull::stage_sibling_sources(&roots, &source_path));
    // Unresolvable custom-namespace uses collected for per-site errors.
    let pre_probe: Vec<DiagnosticBlock> = if mime == ash_resolve::mime::MXML {
        diagnostics::mxml_unknown_types(target, text, &|uri, local| {
            source_path
                .resolve_component(uri, local, &manifests)
                .is_some()
        })
    } else {
        Vec::new()
    };
    let (theme_files, missing_themes) = match &request.shared {
        Some(shared) => super::shared_loads::lock_shared(shared).themes(|| {
            staging::paths::resolve_themes(&paths.theme, &extra.themes, &tokens.flexlib)
        }),
        None => staging::paths::resolve_themes(&paths.theme, &extra.themes, &tokens.flexlib),
    };
    if !missing_themes.is_empty() {
        // Reference `CannotOpen` (exit 1); the winning layer names the
        // source (CLI themes win over config themes in `resolve_themes`).
        let source = if paths.theme.is_empty() {
            "flex-config.xml"
        } else {
            "command line"
        };
        for missing in &missing_themes {
            let err = ash_config::compat::CompatError::cannot_open(source, missing);
            diagnostics::emit_compat_errors(std::slice::from_ref(&err), stderr, request.records);
        }
        return Err(ExitCode::from(1));
    }
    let (css_roots, theme_swcs) = sort_theme_roots(&theme_files, stderr);
    roots.extend(css_roots);
    let flexlib_bundles = match &request.shared {
        Some(shared) => super::shared_loads::lock_shared(shared).flexlib_properties(|| {
            staging::env::stage_properties_bundles(&tokens.flexlib, &locales)
        }),
        None => staging::env::stage_properties_bundles(&tokens.flexlib, &locales),
    };
    for bundle in flexlib_bundles {
        let source = Source::file(&bundle, ash_resolve::mime::PROPERTIES);
        if !roots.iter().any(|root| root.name == source.name) {
            roots.push(source);
        }
    }
    // Workdir `.properties` bundles on `-source-path` (Java
    // `CompilerAPI.findResourceBundle`, `CompilerAPI.java:3278-3310`):
    // a bundle named by `@Resource` is resolved through `sourcePath`, so
    // the file must be a compilation root to reach the `I18n` slot.
    for bundle in staging::env::stage_source_path_properties(&source_path) {
        let source = Source::file(&bundle, ash_resolve::mime::PROPERTIES);
        if !roots.iter().any(|root| root.name == source.name) {
            roots.push(source);
        }
    }

    // SWC side: assembled once per multi-target invocation and cloned
    // per target (diagnostics + seed symbols replayed); legacy mode
    // loads per compile (`shared_loads::swc_side_for` owns the split).
    benchmark_load_start(bench);
    let (libpath, link_libraries, link_externs) = super::shared_loads::swc_side_for(
        request,
        &extra,
        &locales,
        theme_swcs,
        &mut symbols,
        stderr,
    )?;
    let loaded = libpath.as_ref().map_or(0, |l| l.locations().len());
    benchmark_loaded(bench, loaded);
    // Locale bundles compile from the RB SWCs' `.properties` entries; they
    // link only when a framework script's `[ResourceBundle]` edge reaches them.
    if let Some(libpath) = &libpath {
        for source in staging::locale::locale_bundle_sources(libpath, &locales) {
            if !roots.iter().any(|root| root.name == source.name) {
                roots.push(source);
            }
        }
    }

    // Link-side SWC context (real `library.swf` ABCs). The first-wins group
    // handle seeds the same symbols without re-walking `CachedSwc.catalog`;
    // `None` (no SDK libs) keeps the placeholder-only link. Dynamic RSL SWCs
    // are excluded from the link (`getRslExcludedLibraries`) and load at
    // runtime instead, so they enter with extern linkage.
    let mut link_extras: Vec<PathBuf> = link_libraries
        .into_iter()
        .filter(|path| !dynamic_rsl_swcs.contains(path))
        .collect();
    for locale in &locales {
        let dir = Path::new(&tokens.flexlib).join("locale").join(locale);
        if dir.is_dir() {
            link_extras.push(dir);
        }
    }
    let extern_paths: Vec<PathBuf> = link_externs
        .iter()
        .chain(dynamic_rsl_swcs.iter())
        .cloned()
        .collect();
    let framework_inputs =
        super::shared_loads::framework_inputs_for(request, &link_extras, &extern_paths);
    if let Some(inputs) = &framework_inputs {
        framework::seed_symbols_from_group(&mut symbols, &inputs.group);
    }
    // Config-driven globals: a config-declared external-library entry is
    // what supplies `Object`. When a replacement config declares externs
    // but none of them defines `Object`, the reference ASC rejects the
    // first AS class. CLI-only append forms and hermetic fixtures keep
    // the documented permissive deviation.
    let extern_declared = staging::swc_inputs::has_config_external_library_declaration(
        config_texts,
        &tokens.flexlib,
        args.target_player
            .target_player
            .as_deref()
            .unwrap_or(&config.target_player.value),
    );
    // A replacement `-load-config` chain owns the extern set completely;
    // the append form (`+=`) keeps the default config's globals, as does
    // an empty CLI config list (hermetic fixture runs).
    let replacement_config = !args.invocation.load_config.is_empty() && !args.load_config_append();
    if mime == ash_resolve::mime::AS
        && extern_declared
        && replacement_config
        && let Some(diagnostic) =
            super::validate_stage::missing_base_class_diagnostic(target, text, &symbols)
    {
        let _ = write!(stderr, "{}", diagnostic.render());
        collect_block(request.records, &diagnostic);
        return Err(ExitCode::from(1));
    }

    // Bare `-runtime-shared-libraries` URLs (always runtime-loaded).
    let mut runtime_urls: Vec<String> = Vec::new();
    for value in &swc_rsl.runtime_shared_libraries {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !runtime_urls.contains(&piece.to_string()) {
                runtime_urls.push(piece.to_string());
            }
        }
    }
    // Static linkage suppresses RSL progress/warnings; bare URLs always runtime-load.
    let rsl_configured = dynamic_rsl || !runtime_urls.is_empty();

    let (compat_version, swc_version_offenders) =
        super::validate_stage::swc_version_check(&symbols, args);

    benchmark_finish_stage(bench, config, stdout);

    Ok(Staged {
        extra,
        locales,
        pre_probe,
        roots,
        theme_files,
        libpath,
        framework_inputs,
        symbols,
        source_path,
        frames,
        rsl_links,
        rsl_configured,
        runtime_urls,
        swc_version_offenders,
        compat_version,
        manifests,
        pending_warnings,
    })
}
