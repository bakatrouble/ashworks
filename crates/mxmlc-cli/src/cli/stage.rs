//! Compile staging: config extras, source path, manifests, extra roots,
//! theme staging, and SWC-side loading (framework seeding + link inputs).
//!
//! Mirrors `Mxmlc` source-path setup plus blocker-7 staging; pure
//! preparation — the driver runs in [`super::drive`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_compiler_core::{Source, SymbolTable};

use super::diagnostics;
use super::framework;
use super::stage_roots::{build_source_path, check_package_rule, sort_theme_roots};
use crate::staging;

pub(crate) use super::stage_roots::Staged;

/// Stage everything the driver and linker need (early exits mirror
/// the single-file pipeline: package rule → 1, missing theme → 2).
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "single staging pipeline mirroring sequential FileConfigurator passes; splitting would scatter early-exit order"
)]
pub(crate) fn stage_inputs(
    request: &super::compile::CompileRequest<'_>,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Staged, ExitCode> {
    let target = request.target;
    let config = request.config;
    let tokens = request.tokens;
    let args = request.args;
    let config_texts = request.config_texts;
    let Some(mime) = diagnostics::mime_for_target(target) else {
        // Java reports the canonical absolute file name here
        // (`FileSpec.UnsupportedFileType` over a `LocalFile`).
        let shown = super::all_warnings::absolutize(target);
        let _ = writeln!(stderr, "Error: Unsupported file type: {shown}");
        return Err(ExitCode::from(1));
    };
    // Blocker-7 extras (source-path, namespaces, themes, RSLs) layered
    // in file order like sequential `FileConfigurator.load` passes.
    let text_refs: Vec<&str> = config_texts.iter().map(String::as_str).collect();
    let extra = staging::config::parse_extra_config_files(
        &text_refs
            .iter()
            .zip(request.config_paths.iter())
            .map(|(text, path)| (*text, Some(path.as_str())))
            .collect::<Vec<_>>(),
    );
    // Effective locales: CLI `-locale` wins, else config `<locale>`.
    let locales = config.compiler.locale.value.clone();
    // Compat option errors surface before any compile work (exit 1).
    let cli_rsl_errors = staging::validate::validate_rsl_cli(&args.runtime_shared_library_path);
    let (_, cfg_rsl_errors) = flex_config::compat::wire::resolve_rsls(&text_refs, &[]);
    if !cli_rsl_errors.is_empty() || !cfg_rsl_errors.is_empty() {
        for line in &cli_rsl_errors {
            let _ = writeln!(stderr, "{line}");
        }
        for err in &cfg_rsl_errors {
            let _ = writeln!(stderr, "{err}");
        }
        return Err(ExitCode::from(6)); // sentinel: caller prints StartMessage
    }
    // RSL linkage: explicit `-static-link…` wins; else a CLI
    // `-runtime-shared-library-path` forces dynamic; else config default.
    let cli_rsl_values = args.runtime_shared_library_path.clone();
    let static_link = match args.static_link_rsl {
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
        let _ = writeln!(stderr, "{line}");
        return Err(ExitCode::from(1));
    }
    let (rsl_links, digest_failures) = if dynamic_rsl {
        staging::validate::dynamic_rsl_links(&rsl_groups, &tokens.flexlib)
    } else {
        (Vec::new(), Vec::new())
    };
    let loaderless = mime == flex_compiler_core::mime::AS
        && args.frames_frame.is_empty()
        && extra.frames.is_empty();
    let explicit_dynamic = args.static_link_rsl == Some(false);
    let digest_fatal = !digest_failures.is_empty()
        && (!loaderless
            || explicit_dynamic
            || digest_failures
                .iter()
                .any(|failure| rsl_referenced(&failure.swc, &tokens.flexlib, text)));
    if digest_fatal {
        for failure in &digest_failures {
            let _ = writeln!(stderr, "{target}: Error: {}", failure.body());
        }
        return Err(ExitCode::from(1));
    }
    // Services destinations without channels fail like the reference.
    if let Some((first, second)) =
        super::validate_stage::check_services_content(&args.swc.compiler_services)
    {
        let _ = writeln!(stderr, "{first}");
        let _ = writeln!(stderr, "{second}");
        return Err(ExitCode::from(1));
    }
    let dynamic_rsl_swcs = if dynamic_rsl {
        framework::rsl_swc_paths(&rsl_groups, &tokens.flexlib)
    } else {
        Vec::new()
    };
    // Strict frames: label-first + colon-folded, config + CLI merged
    // (`BadFrameParameters` exit 1, like `FramesConfiguration.cfgFrame`).
    let (strict_frames, frame_errors) =
        flex_config::compat::wire::resolve_frames(&text_refs, &args.frames_frame);
    if !frame_errors.is_empty() {
        for err in &frame_errors {
            let _ = writeln!(stderr, "{err}");
        }
        return Err(ExitCode::from(6)); // sentinel: caller prints StartMessage
    }
    let frames: Vec<staging::FrameEntry> = strict_frames
        .into_iter()
        .map(|frame| staging::FrameEntry {
            label: frame.label,
            classes: frame.classes,
        })
        .collect();

    check_package_rule(target, mime, text, stderr)?;

    let mut symbols = SymbolTable::default();

    // AS3 semantic probe errors surface here in reference shape (exit ==
    // `Error:` count), so a driver abort can never mask them.
    if mime == flex_compiler_core::mime::AS {
        let probe = super::validate_stage::as3_semantic_probe(target, text);
        if !probe.is_empty() {
            for line in &probe {
                let _ = writeln!(stderr, "{line}");
            }
            return Err(ExitCode::from(u8::try_from(probe.len()).unwrap_or(u8::MAX)));
        }
        // Warning blocks (lint + bindable + deprecation + alias) gated by
        // the `-warnings` master switch in the caller-visible config.
        if config.compiler.warnings.value {
            let warns = super::all_warnings::as3_all_warnings(
                target,
                text,
                config.compiler.show_actionscript_warnings.value,
                config.compiler.show_binding_warnings.value,
                &args.swc.includes,
            );
            for line in warns {
                let _ = writeln!(stderr, "{line}");
            }
        }
    }

    let source_path = build_source_path(target, args, &extra, tokens, &locales);

    // Overlapping source-path entries warn once and keep compiling.
    if let Some(warning) = staging::overlap::source_path_overlap_warning(&source_path.directories) {
        // Logger block separator: a following diagnostic lands after a
        // blank line (normalization pops it when this warning is alone).
        let _ = writeln!(stderr, "{warning}\n");
    }

    // Namespace manifests via `flex-config` accumulation; unreadable
    // manifests are `CannotOpen` errors.
    let (manifests, ns_errors) =
        staging::paths::load_manifests_strict(&text_refs, &args.namespace, &tokens.flexlib);
    if !ns_errors.is_empty() {
        for line in &ns_errors {
            let _ = writeln!(stderr, "{line}");
        }
        return Err(ExitCode::from(1));
    }

    // Extra roots: MXML siblings + themes + `.properties` bundles.
    let mut roots = vec![Source::file(target, mime)];
    if mime == flex_compiler_core::mime::MXML {
        roots.extend(staging::paths::stage_mxml_components(
            text,
            &source_path,
            &manifests,
        ));
    }
    // `-includes` classes stage as roots before the sibling pull,
    // so references from included units pull too.
    staging::pull::stage_include_sources(&mut roots, &args.swc.includes, &source_path);
    // Source-path sibling pull (`SourceList` half of
    // `resolveInheritance`): unprovided syntactic references become roots.
    roots.extend(staging::pull::stage_sibling_sources(&roots, &source_path));
    // Unresolvable custom-namespace uses collected for per-site errors.
    let pre_probe: Vec<String> = if mime == flex_compiler_core::mime::MXML {
        diagnostics::mxml_unknown_types(target, text, &|uri, local| {
            source_path
                .resolve_component(uri, local, &manifests)
                .is_some()
        })
    } else {
        Vec::new()
    };
    let (theme_files, missing_themes) =
        staging::paths::resolve_themes(&args.theme, &extra.themes, &tokens.flexlib);
    if !missing_themes.is_empty() {
        // Reference `CannotOpen` (exit 1); the winning layer names the
        // source (CLI themes win over config themes in `resolve_themes`).
        let source = if args.theme.is_empty() {
            "flex-config.xml"
        } else {
            "command line"
        };
        for missing in &missing_themes {
            let _ = writeln!(
                stderr,
                "{}",
                flex_config::compat::CompatError::cannot_open(source, missing).to_reference_line()
            );
        }
        return Err(ExitCode::from(1));
    }
    let (css_roots, theme_swcs) = sort_theme_roots(&theme_files, stderr);
    roots.extend(css_roots);
    for bundle in staging::env::stage_properties_bundles(&tokens.flexlib, &locales) {
        let source = Source::file(&bundle, flex_compiler_core::mime::PROPERTIES);
        if !roots.iter().any(|root| root.name == source.name) {
            roots.push(source);
        }
    }
    // Workdir `.properties` bundles on `-source-path` (Java
    // `CompilerAPI.findResourceBundle`, `CompilerAPI.java:3278-3310`):
    // a bundle named by `@Resource` is resolved through `sourcePath`, so
    // the file must be a compilation root to reach the `I18n` slot.
    for bundle in staging::env::stage_source_path_properties(&source_path) {
        let source = Source::file(&bundle, flex_compiler_core::mime::PROPERTIES);
        if !roots.iter().any(|root| root.name == source.name) {
            roots.push(source);
        }
    }

    let (libpath, link_libraries, link_externs) = staging::swc_side::load_swc_side(
        target,
        tokens,
        args,
        config,
        &extra,
        config_texts,
        &locales,
        theme_swcs,
        &mut symbols,
        stderr,
    )?;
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
    let framework_inputs = framework::load_framework_inputs(
        tokens,
        &link_extras,
        &link_externs
            .iter()
            .chain(dynamic_rsl_swcs.iter())
            .cloned()
            .collect::<Vec<PathBuf>>(),
    );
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
            .as_deref()
            .unwrap_or(&config.target_player.value),
    );
    // A replacement `-load-config` chain owns the extern set completely;
    // the append form (`+=`) keeps the default config's globals, as does
    // an empty CLI config list (hermetic fixture runs).
    let replacement_config = !args.load_config.is_empty() && !args.load_config_append();
    if mime == flex_compiler_core::mime::AS
        && extern_declared
        && replacement_config
        && let Some(diagnostic) =
            super::validate_stage::missing_base_class_diagnostic(target, text, &symbols)
    {
        let _ = writeln!(stderr, "{diagnostic}");
        return Err(ExitCode::from(1));
    }

    // Bare `-runtime-shared-libraries` URLs (always runtime-loaded).
    let mut runtime_urls: Vec<String> = Vec::new();
    for value in &args.swc.runtime_shared_libraries {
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

    if args.swc.benchmark == Some(true) {
        let loaded = libpath.as_ref().map_or(0, |l| l.locations().len());
        for line in super::validate_stage::benchmark_stage_lines(loaded) {
            let _ = writeln!(stdout, "{line}");
        }
    }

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
        projector_exe: args.swc.dotted.projector.as_ref().is_some_and(|p| {
            // `getProjector()` resolves through the path resolver: a
            // missing projector file is null (plain `.swf` output).
            std::path::Path::new(p).exists()
                || std::path::Path::new(&tokens.flexlib)
                    .join("..")
                    .join("bin")
                    .join(p)
                    .exists()
                || std::path::Path::new(&tokens.flexlib).join(p).exists()
        }),
        swc_version_offenders,
        compat_version,
        manifests,
    })
}

/// Whether the target text references any class defined by a digest-less
/// RSL SWC (slash, dotted, colon, or short form): the reference verifies
/// digests for RSLs it actually links, so only a referenced SWC keeps the
/// fatal digest error on loaderless targets.
fn rsl_referenced(swc_arg: &str, flexlib: &str, text: &str) -> bool {
    let resolved = staging::paths::resolve_entry(swc_arg, flexlib);
    let path = std::path::Path::new(&resolved);
    if !path.is_file() {
        return false;
    }
    let mut cache = flex_swc::SwcCache::new();
    let locations = cache.load_path(path).unwrap_or_default();
    let Some(catalog) = locations
        .first()
        .and_then(|loc| cache.get(loc))
        .map(|cached| &cached.catalog)
    else {
        return false;
    };
    let Some(library) = catalog.libraries.get(flex_swc::archive::LIBRARY_SWF) else {
        return false;
    };
    let mut names: Vec<String> = Vec::new();
    for script in &library.scripts {
        names.push(script.name.replace('/', "."));
        if let Some(short) = script.name.rsplit('/').next() {
            names.push(short.to_string());
        }
        for def in &script.defs {
            names.push(def.replace(':', "."));
            if let Some(short) = def.rsplit(':').next() {
                names.push(short.to_string());
            }
        }
    }
    names
        .iter()
        .any(|name| !name.is_empty() && text.contains(name))
}
