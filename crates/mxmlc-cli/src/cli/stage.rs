//! Compile staging: config extras, source path, manifests, extra roots,
//! theme staging, and SWC-side loading (framework seeding + link inputs).
//!
//! Mirrors `Mxmlc` source-path setup plus blocker-7 staging; pure
//! preparation — the driver runs in [`super::drive`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_compiler_core::{Source, SourcePath, SwcLibpath, SymbolTable};

use super::diagnostics;
use super::framework;
use super::stage_roots::{build_source_path, check_package_rule, sort_theme_roots};
use crate::staging;

pub(crate) struct Staged {
    pub(crate) extra: staging::ExtraConfig,
    pub(crate) locales: Vec<String>,
    pub(crate) pre_probe: Vec<String>,
    pub(crate) roots: Vec<Source>,
    pub(crate) theme_files: Vec<PathBuf>,
    pub(crate) libpath: Option<SwcLibpath>,
    pub(crate) framework_inputs: Option<framework::FrameworkInputs>,
    pub(crate) symbols: SymbolTable,
    pub(crate) source_path: SourcePath,
    /// Strict `-frames.frame` entries (config + CLI merged, label-first,
    /// colon-folded) replacing the lenient `extra.frames` in the pipeline.
    pub(crate) frames: Vec<staging::FrameEntry>,
    /// Dynamic RSL link entries (empty when statically linked).
    pub(crate) rsl_links: Vec<flex_linker::RslLink>,
    /// `true` when RSLs are configured (`-runtime-shared-library-path`,
    /// `-runtime-shared-libraries`, or config RSLs): with a loader frame
    /// the movie logs `Required RSLs:`, without one it warns
    /// (`MissingFactoryClassInFrameMetadata`) and links statically.
    pub(crate) rsl_configured: bool,
    /// Bare runtime-shared-library URLs (`-runtime-shared-libraries`),
    /// printed under `Required RSLs:` when a loader frame exists.
    pub(crate) runtime_urls: Vec<String>,
}

/// Stage everything the driver and linker need: extras, locales, the
/// source-path package rule, roots (target + staged siblings + themes),
/// the SWC side (seeded symbols + link inputs). Early exits mirror the
/// single-file pipeline (package rule → 1, missing theme → 2).
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "single staging pipeline mirroring sequential FileConfigurator passes; splitting would scatter early-exit order"
)]
pub(crate) fn stage_inputs(
    request: &super::compile::CompileRequest<'_>,
    text: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Staged, ExitCode> {
    let target = request.target;
    let config = request.config;
    let tokens = request.tokens;
    let args = request.args;
    let config_texts = request.config_texts;
    let Some(mime) = diagnostics::mime_for_target(target) else {
        let _ = writeln!(stderr, "Error: Unsupported file type: {target}");
        return Err(ExitCode::from(1));
    };
    // Blocker-7 extras: the config sections the covered `flex-config`
    // subset ignores (source-path, namespaces, themes, RSLs), layered in
    // file order like sequential `FileConfigurator.load` passes.
    let text_refs: Vec<&str> = config_texts.iter().map(String::as_str).collect();
    let extra = staging::config::parse_extra_config(&text_refs);
    // Effective locales: CLI `-locale` wins (already layered into the
    // resolved config), else the config `<locale>` list (SDK: `en_US`).
    let locales = config.compiler.locale.value.clone();
    // Compat option errors surface before any compile work (reference exit
    // 1, `{source}: Error: {body}` lines measured against the binary SDK).
    let cli_rsl_errors = staging::validate::validate_rsl_cli(&args.runtime_shared_library_path);
    let (_, cfg_rsl_errors) = flex_config::compat::wire::resolve_rsls(&text_refs, &[]);
    if !cli_rsl_errors.is_empty() || !cfg_rsl_errors.is_empty() {
        for line in &cli_rsl_errors {
            let _ = writeln!(stderr, "{line}");
        }
        for err in &cfg_rsl_errors {
            let _ = writeln!(stderr, "{err}");
        }
        return Err(ExitCode::from(1));
    }
    // RSL linkage: an explicit `-static-link-runtime-shared-libraries`
    // wins; else a CLI `-runtime-shared-library-path` forces dynamic
    // (`setOverrideStaticLinkRsl(false)` — the option "takes effect");
    // otherwise the config default (SDK: true) applies.
    let cli_rsl_values = args.runtime_shared_library_path.clone();
    let static_link = match args.static_link_rsl {
        Some(v) => v,
        None if !cli_rsl_values.is_empty() => false,
        None => extra.static_link_rsl,
    };
    // Config-file RSLs never reach the runtime list: with the static
    // default they are dropped at parse time (`getStaticLinkRsl()`), and
    // no corpus case sets static false in config. They still link
    // statically (see `load_swc_side`). The runtime fork is CLI-only.
    let rsl_requested = !cli_rsl_values.is_empty();
    let dynamic_rsl = !static_link && rsl_requested;
    // Dynamic RSL link entries + digest verification (SWC files only, so
    // this runs at stage time; failures are link errors, exit 1).
    let rsl_groups = framework::parse_cli_rsls(&cli_rsl_values);
    // Unreadable RSL SWCs fail like the reference `SwcNotLoaded` +
    // `FilesNotRead` pair (no `StartMessage`, no suffix).
    if dynamic_rsl {
        if let Some(line) = super::validate_stage::check_rsl_loadable(&rsl_groups, &tokens.flexlib)
        {
            let _ = writeln!(stderr, "{line}");
            return Err(ExitCode::from(1));
        }
    }
    let (rsl_links, digest_failures) = if dynamic_rsl {
        staging::validate::dynamic_rsl_links(&rsl_groups, &tokens.flexlib)
    } else {
        (Vec::new(), Vec::new())
    };
    // Digest verification only runs when the RSL info object is generated,
    // which needs a loader frame (`PreLink.codegenRslInfoObject`): a
    // loaderless target (plain ActionScript with no `-frames.frame` entries)
    // warns (`MissingFactoryClassInFrameMetadata`) and links statically
    // instead. An unreferenced digest-less SWC is never verified there
    // (r01/r02 exit 0 like the reference); an explicitly forced dynamic
    // link (`--static-link-runtime-shared-libraries=false`) or a target
    // that actually references the RSL keeps the fatal
    // `MissingUnsignedLibraryDigest` (pinned unit shapes).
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
    // Services files whose destinations declare no channels fail like the
    // reference `ServicesDependenciesWrapper` (exception + the follow-on
    // NPE line, no `StartMessage`, no suffix).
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
        return Err(ExitCode::from(1));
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

    // AS3 semantic rejections the driver accepts (arity, metadata, access,
    // overrides, interfaces, duplicates): surface them here in reference
    // shape with exit == `Error:` count, so a driver abort on the same
    // input can never mask them with its single-error rendering.
    if mime == flex_compiler_core::mime::AS {
        let probe = super::validate_stage::as3_semantic_probe(target, text);
        if !probe.is_empty() {
            for line in &probe {
                let _ = writeln!(stderr, "{line}");
            }
            return Err(ExitCode::from(u8::try_from(probe.len()).unwrap_or(u8::MAX)));
        }
    }

    let source_path = build_source_path(target, args, &extra, tokens, &locales);

    // Overlapping source-path entries warn once and keep compiling
    // (`SourcePathBase.ClasspathOverlap`, a warning — exit 0).
    if let Some(warning) = staging::overlap::source_path_overlap_warning(&source_path.directories) {
        let _ = writeln!(stderr, "{warning}");
    }

    // Namespace manifests through `flex-config` accumulation (same-URI
    // appends, first-seen order, multi-manifest groups), anchored at the
    // frameworks dir; unreadable manifests are `CannotOpen` errors.
    let (manifests, ns_errors) =
        staging::paths::load_manifests_strict(&text_refs, &args.namespace, &tokens.flexlib);
    if !ns_errors.is_empty() {
        for line in &ns_errors {
            let _ = writeln!(stderr, "{line}");
        }
        return Err(ExitCode::from(1));
    }

    // Extra driver roots: MXML custom-component siblings resolved through
    // manifests / package-form namespaces, plus theme stylesheets, plus
    // `.properties` resource bundles for the `I18n` driver slot.
    let mut roots = vec![Source::file(target, mime)];
    if mime == flex_compiler_core::mime::MXML {
        roots.extend(staging::paths::stage_mxml_components(
            text,
            &source_path,
            &manifests,
        ));
    }
    // Source-path sibling pull (the `SourceList` half of
    // `resolveInheritance` at stage time): every `.as` root's syntactic
    // references that resolve to files no root provides become new roots,
    // to a fixpoint. Without this, cross-file uses (`helpers.Util`,
    // `use namespace nsA`) fail `Analyze1` before the driver's post-batch
    // pull ever runs.
    roots.extend(staging::pull::stage_sibling_sources(&roots, &source_path));
    // Custom-namespace component uses that no staged root provides are
    // unresolvable here; collect them so a driver abort on the first one can
    // still report every use site like the reference. Tags that resolve
    // through the source path (`.as`, `.mxml`, `.fxg` views) are not errors.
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

    // Bare `-runtime-shared-libraries` URLs (always runtime-loaded, never
    // statically linked) plus the RSL-configured flag driving the
    // `Required RSLs:` / `MissingFactoryClass` fork in the movie emit.
    // Config-file RSLs never reach the runtime list (dropped at parse
    // time under the static default), so only CLI entries count here.
    let mut runtime_urls: Vec<String> = Vec::new();
    for value in &args.swc.runtime_shared_libraries {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !runtime_urls.contains(&piece.to_string()) {
                runtime_urls.push(piece.to_string());
            }
        }
    }
    let rsl_configured = !cli_rsl_values.is_empty() || !runtime_urls.is_empty();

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
