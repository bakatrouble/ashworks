//! XFL `scripts/*.as` closure compile: the document class
//! and every exported linkage class (plus their dependency
//! closure) compiled through the normal driver/prelink/link
//! machinery — the same staging, adapters, framework closure
//! and extern collection a plain `.as` target drives — so the
//! XFL path embeds program code exactly like Flash publish
//! instead of only timeline-generated stub classes.
//!
//! Sources are handed to the driver verbatim: decompiler output
//! fixes belong in the decompiler, so scripts the ASC rejects
//! fail with the compiler's own typed diagnostics.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_driver::{Driver, NullBenchmark, SwcAdapter};
use ash_prelink::prelink::DependencyPreLink;
use ash_resolve::{CompileConfig, SourcePath, SymbolTable};

use super::compile::CompileRequest;
use super::drive::Driven;
use super::xfl_script_files::{authored_source_dirs, pulled_qnames, qname_relpath, script_sources};
use super::{closure, framework, movie_emit, shared_loads};
use crate::mxmlc::movie::reach::reachable_unit_names;
use crate::mxmlc::staging;

/// One compiled scripts closure ready for `link_movie`:
/// link units (primary-ABC merged), framework scripts,
/// externs, and unit reachability from the XFL roots.
pub(crate) struct XflScripts {
    pub(crate) units: Vec<ash_linker::LinkUnit>,
    pub(crate) framework: Vec<ash_linker::FrameworkScript>,
    pub(crate) externs: HashSet<String>,
    pub(crate) reachable: HashSet<String>,
}

/// Compile the XFL scripts closure for `root_qnames`
/// (document class first when authored, then every linkage
/// class). `doc_qname` marks the root unit when authored.
#[expect(
    clippy::too_many_arguments,
    reason = "driver wiring threads the compile request pieces verbatim"
)]
#[expect(
    clippy::too_many_lines,
    reason = "scripts-closure compile kept sequential through driver wiring, prelink, and link"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "branch structure mirrors the mxmlc drive sequence verbatim"
)]
pub(crate) fn compile_scripts(
    request: &CompileRequest<'_>,
    package: &ash_xfl::XflPackage,
    root_qnames: &[String],
    doc_qname: Option<&str>,
    strict_override: Option<bool>,
    omit_trace_override: Option<bool>,
    optimize_override: Option<bool>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<XflScripts, ExitCode> {
    let target = request.target;
    let config = request.config;
    let tokens = request.tokens;
    let args = request.args;
    let text_refs: Vec<&str> = request.config_texts.iter().map(String::as_str).collect();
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
        Some(shared) => shared_loads::lock_shared(shared).extra_config(parse_extra),
        None => parse_extra(),
    };
    let locales = config.compiler.locale.value.clone();
    let folder = Path::new(target).is_dir();
    let authored_dirs = authored_source_dirs(package, folder, target);
    let sources = script_sources(
        request,
        package,
        root_qnames,
        &authored_dirs,
        &args.paths.source_path_values(),
        &extra.source_path,
        &locales,
        stderr,
    )?;
    let mut dirs = sources.source_dirs.clone();
    let parent_entry = if dirs.is_empty() {
        ".".to_string()
    } else {
        dirs.remove(0)
    };
    let source_path = SourcePath::from_directories_and_parent(
        parent_entry,
        dirs.clone(),
        config.compiler.allow_source_path_overlap.value,
    );
    // Link-time embed resolution reads the same directory list the
    // driver searched (parent included, as in the plain `.as`
    // drive): leading-slash `[Embed]` sources resolve under the
    // scripts dir through it.
    let source_path_dirs: Vec<PathBuf> =
        source_path.directories.iter().map(PathBuf::from).collect();

    let (manifests, ns_errors) = match &request.shared {
        Some(shared) => shared_loads::lock_shared(shared).manifests(|| {
            staging::paths::load_manifests_strict(
                &text_refs,
                &args.paths.namespace,
                &tokens.flexlib,
            )
        }),
        None => staging::paths::load_manifests_strict(
            &text_refs,
            &args.paths.namespace,
            &tokens.flexlib,
        ),
    };
    if !ns_errors.is_empty() {
        for line in &ns_errors {
            let _ = writeln!(stderr, "{line}");
        }
        return Err(ExitCode::from(1));
    }

    let mut symbols = SymbolTable::default();
    let (libpath, link_libraries, link_externs) =
        shared_loads::swc_side_for(request, &extra, &locales, Vec::new(), &mut symbols, stderr)?;
    let mut link_extras: Vec<PathBuf> = link_libraries;
    for locale in &locales {
        let dir = Path::new(&tokens.flexlib).join("locale").join(locale);
        if dir.is_dir() {
            link_extras.push(dir);
        }
    }
    let extern_paths: Vec<PathBuf> = link_externs;
    let framework_inputs = shared_loads::framework_inputs_for(request, &link_extras, &extern_paths);
    if let Some(inputs) = &framework_inputs {
        framework::seed_symbols_from_group(&mut symbols, &inputs.group);
    }
    // Hermetic compiles (no framework SWCs) drop strict member
    // checks, mirroring the stage's documented permissive
    // deviation; authored/config strict applies otherwise.
    let strict = if framework_inputs.is_some() {
        strict_override.unwrap_or(config.compiler.strict.value)
    } else {
        false
    };
    let keep_generated =
        config.compiler.keep_generated_actionscript.value && !request.args.is_check_mode();
    let keep_config = super::drive_keep_config::keep_config_for(
        request,
        keep_generated,
        super::compile::generated_dir(request),
        &[],
        &[],
        &[],
        &[],
        extra.preloader.as_deref(),
    );
    let defines = super::compile::config_defines(args);
    let (mut asc, mxml, css, fxg, i18n) = super::adapters::configured_adapters(
        request,
        strict,
        &defines,
        &source_path,
        &keep_config,
        &locales,
        &manifests,
    );
    // Authored OmitTraceActions wins over the config default
    // (the timeline generator path already honors it).
    if let Some(omit) = omit_trace_override {
        asc.omit_trace_statements = omit;
    }
    if let Some(opt) = optimize_override {
        asc.optimize = opt;
    }
    let swc_adapter = SwcAdapter::new();
    let mut pre_link = DependencyPreLink::new(source_path.clone());
    if let Some(libpath) = libpath {
        pre_link = pre_link.with_swc(libpath);
    }
    let mut pre_link = pre_link
        .with_jobs(request.args.effective_jobs())
        .with_config(keep_config);
    let driver_config = CompileConfig {
        conservative: false,
        strict,
        warnings: config.compiler.show_actionscript_warnings.value,
        source_overlays: sources.overlays.clone(),
        jobs: request.args.effective_jobs(),
        max_errors: args.diagnostics_extras.effective_max_errors(),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        driver_config,
        vec![
            &asc as &dyn ash_resolve::SubCompiler,
            &mxml,
            &swc_adapter,
            &i18n,
            &css,
            &fxg,
        ],
        &mut bench,
    );
    let root_target = if doc_qname.is_some() {
        sources.root_target.clone()
    } else {
        sources
            .roots
            .first()
            .map_or_else(|| sources.root_target.clone(), |s| s.name.clone())
    };
    // Sibling pull (plain-drive parity): wildcard/package-resolved
    // bare names stage as roots + reachability roots, or link drops them.
    let pulled = staging::pull::stage_sibling_sources(&sources.roots, &source_path);
    let pulled_qnames = pulled_qnames(&pulled, &source_path.directories);
    let mut roots = sources.roots;
    roots.extend(pulled);
    let root_count = roots.len();
    let link_input = match driver.compile(roots, &mut symbols, &mut pre_link) {
        Ok(input) => input,
        Err(error) => {
            let doc_text = doc_file_text(request, package, doc_qname);
            return Err(super::drive_errors::map_driver_error(
                &error,
                target,
                &doc_text,
                Vec::new(),
                args.diagnostics_extras.effective_max_errors(),
                stdout,
                stderr,
            ));
        }
    };
    for warning in &driver.warnings {
        let _ = writeln!(stderr, "{warning}\n");
    }
    for unit in &link_input.units {
        for diag in &unit.diags {
            let _ = writeln!(stderr, "{diag}");
        }
    }
    let link_driven = Driven {
        link_input,
        symbols,
        extra,
        locales,
        theme_files: Vec::new(),
        framework_inputs,
        frames: Vec::new(),
        rsl_links: Vec::new(),
        rsl_configured: false,
        runtime_urls: Vec::new(),
        root_count,
        source_path_dirs,
    };
    let units = match movie_emit::link_units(
        &link_driven,
        &root_target,
        ash_resolve::mime::AS,
        args.effective_jobs(),
    ) {
        Ok(units) => units,
        Err(message) => {
            let _ = writeln!(stderr, "{target}: Error: {message}");
            return Err(ExitCode::from(1));
        }
    };
    let local_defs = movie_emit::local_definitions(&units);
    let mut extra_roots: Vec<String> = root_qnames.to_vec();
    extra_roots.extend(pulled_qnames);
    extra_roots.extend(closure::forced_generated_roots(
        &link_driven.link_input.units,
    ));
    let reachable = reachable_unit_names(&units, &extra_roots);
    let forced_externs = HashSet::new();
    let resolution = closure::resolve_framework_closure(
        &closure::ClosureRequest {
            units: &units,
            reachable: &reachable,
            local_defs: &local_defs,
            framework_inputs: link_driven.framework_inputs.as_deref(),
            extra_roots: &extra_roots,
            inheritance_only: args.swc_rsl.include_inheritance_dependencies_only == Some(true),
            target,
            locales: &link_driven.locales,
            forced_externs: &forced_externs,
        },
        stderr,
    )?;
    let framework_linked: HashSet<String> = resolution
        .framework_scripts
        .iter()
        .flat_map(|script| script.defs.iter().cloned())
        .collect();
    let externs = movie_emit::collect_externs(
        &link_driven,
        &framework_linked,
        &resolution.framework_externs,
        &forced_externs,
    );
    Ok(XflScripts {
        units,
        framework: resolution.framework_scripts,
        externs,
        reachable,
    })
}

fn doc_file_text(
    request: &CompileRequest<'_>,
    package: &ash_xfl::XflPackage,
    doc_qname: Option<&str>,
) -> String {
    let Some(qname) = doc_qname else {
        return String::new();
    };
    let rel = format!("scripts/{}", qname_relpath(qname));
    if Path::new(request.target).is_dir() {
        std::fs::read_to_string(Path::new(request.target).join(&rel)).unwrap_or_default()
    } else {
        package.read_text(&rel).unwrap_or_default()
    }
}

/// Authored AS3Strict override from the publish profile:
/// outer `None` = already-reported gate; inner `None` =
/// unauthored (caller keeps its strict setting).
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
pub(crate) fn publish_strict_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(strict) = ash_xfl_compile::publish_as3_strict(&settings) {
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
#[expect(
    clippy::option_option,
    reason = "outer None = reported gate; inner None = unauthored"
)]
pub(crate) fn publish_omit_trace_override(
    package: &ash_xfl::XflPackage,
    target: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Option<Option<bool>> {
    match package.parse_publish_settings() {
        Ok(Some(settings)) => {
            if let Some(omit) = ash_xfl_compile::publish_omit_trace(&settings) {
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
