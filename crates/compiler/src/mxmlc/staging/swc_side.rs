//! Compile-time SWC side assembly: framework seeding plus CLI/config
//! library-path loading with reference diagnostics.
//!
//! Mirrors the `CompilerSwcContext.load` slice the linker needs: framework
//! `libs/` seeding, CLI/config `-compiler.library-path` entries (reference
//! `SwcNotLoaded` diagnostics, exit 1), locale RB SWCs, `{locale}` entries,
//! theme and RSL SWCs, and the partial-externs gate.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_config::{FlexConfig, TokenContext};
use ash_resolve::{SwcLibpath, SymbolTable};

use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use crate::mxmlc::cli::driver_typed::DiagnosticCollector;
use crate::mxmlc::cli::framework;
use crate::mxmlc::staging::ExtraConfig;
use crate::mxmlc::staging::paths;
use crate::mxmlc::staging::swc_inputs;

/// Effective target-player version (CLI wins, else the resolved config).
pub(crate) fn player_version<'a>(args: &'a MxmlcArgs, config: &'a FlexConfig) -> &'a str {
    args.target_player
        .target_player
        .as_deref()
        .unwrap_or(&config.target_player.value)
}

/// The emitter's superclass chains prefer the effective target player
/// version (`ash_abc_emit::note_target_player`). Which globals are visible to
/// the compiler is decided solely by the resolved external-library
/// entries below (`Configuration.getAllExcludedLibraries` →
/// `CompilerSwcContext.load` rslPath): there is no file-name check and no
/// implicit playerglobal seed. A config that omits its external library
/// path leaves `Object` undefined, exactly like the reference.
fn note_player_version(args: &MxmlcArgs, config: &FlexConfig) {
    ash_resolve::abc_emit::note_target_player(player_version(args, config));
}

/// Loaded SWC side: the driver libpath plus library-linkage and
/// extern-linkage link-side paths.
pub(crate) type SwcSide = (Option<SwcLibpath>, Vec<PathBuf>, Vec<PathBuf>);

/// Sentinel exit code for the partial-externs gate below: the caller
/// writes the (empty) output file at its own per-target output path,
/// then maps this to exit 1. Keeps the side effect out of the shared
/// multi-target template (see `cli::shared_loads::SharedLoads`).
pub(crate) const PARTIAL_EXTERNS: u8 = 7;

/// Compile-time SWC side: framework `libs/` seeding (unchanged), plus
/// CLI/config `-compiler.library-path` entries (reference `SwcNotLoaded`
/// diagnostics, exit 1), locale RB SWCs (`locale/{locale}`, i.e. the
/// expanded config `library-path` entry), `{locale}`-carrying library-path
/// entries, theme SWCs, and RSL SWCs (statically linked — the SDK default).
/// Returns the seeded libpath plus the library-linkage and extern-linkage
/// link-side SWC paths.
#[expect(
    clippy::too_many_arguments,
    reason = "staging threads config, CLI and locale state; a request struct would churn every caller"
)]
pub(crate) fn load_swc_side(
    _target: &str,
    tokens: &TokenContext,
    args: &MxmlcArgs,
    config: &FlexConfig,
    extra: &ExtraConfig,
    config_texts: &[String],
    locales: &[String],
    theme_swcs: Vec<PathBuf>,
    symbols: &mut SymbolTable,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<SwcSide, ExitCode> {
    let mut libpath = framework::seed_framework_symbols(symbols, tokens, args.effective_jobs());
    // CLI/config library-path entries (CLI first): missing entries stay
    // quiet, unreadable ones fail like `SwcCache.getSwc`.
    let (library_inputs, extern_inputs) = swc_inputs::collect_library_inputs(
        args,
        config,
        &tokens.flexlib,
        config_texts,
        player_version(args, config),
    );
    if libpath.is_none()
        && (!locales.is_empty()
            || !theme_swcs.is_empty()
            || !extra.rsls.is_empty()
            || !args.swc_rsl.runtime_shared_library_path.is_empty()
            || !library_inputs.is_empty()
            || !extern_inputs.is_empty())
    {
        libpath = Some(SwcLibpath::default());
    }
    let mut extra_swc_paths: Vec<PathBuf> = theme_swcs;
    extra_swc_paths.extend(framework::rsl_swc_paths(&extra.rsls, &tokens.flexlib));
    extra_swc_paths.extend(framework::rsl_swc_paths(
        &framework::parse_cli_rsls(&args.swc_rsl.runtime_shared_library_path),
        &tokens.flexlib,
    ));
    if let Some(libpath) = libpath.as_mut() {
        // Directory-valued library inputs (config `libs`, `libs/mx`)
        // load through `load_one` -> `SwcCache::load_path`, which
        // honors this count; seeded/other loads already carry it.
        libpath.set_jobs(args.effective_jobs());
        super::locale::load_locale_swcs(libpath, &tokens.flexlib, locales);
        paths::load_locale_library_entries(
            libpath,
            &config.compiler.library_path.value,
            &tokens.flexlib,
            locales,
        );
        for swc in &extra_swc_paths {
            if swc.is_dir() {
                paths::load_swc_dir_flat(libpath, swc);
            } else if swc.is_file() {
                let _ = libpath.load_one(swc);
            }
        }
        libpath.seed_symbols(symbols);
    }
    // Reference-shaped load faults (`SwcNotLoaded`, exit 1) plus the
    // `OldVersion` version warning (exit 0); then the partial-externs gate.
    let (mut link_libraries, link_externs) = swc_inputs::load_library_inputs(
        &mut libpath,
        &library_inputs,
        &extern_inputs,
        stderr,
        records,
    )?;
    // Seed the definitions of exactly the SWCs declared by the layered
    // config/CLI paths (extern group in `CompilerSwcContext.load`). No
    // implicit playerglobal seed, no filename test: a renamed custom
    // external SWC supplies its own definitions, and a config without
    // any external path leaves `Object` undefined.
    if let Some(libpath) = libpath.as_mut() {
        // SDK default config / hermetic fallback: when no replacement
        // config owns the extern set, the player globals come from the
        // SDK layout derived from `flexlib` + target player. A
        // replacement config with declared externs supplies its own
        // globals, so no fallback is added (that is the case the
        // filename heuristic used to mask). The decision is config
        // provenance, never a user-supplied file name.
        let replacement_config =
            !args.invocation.load_config.is_empty() && !args.load_config_append();
        if !replacement_config || extern_inputs.is_empty() {
            let version = player_version(args, config);
            let swc = Path::new(&tokens.flexlib)
                .join("libs/player")
                .join(version)
                .join("playerglobal.swc");
            if swc.is_file() {
                let _ = libpath.load_one(&swc);
            }
        }
        libpath.seed_symbols(symbols);
    }
    note_player_version(args, config);
    let extern_symbols = swc_inputs::collect_extern_symbols(args, config_texts);
    let displays: Vec<(String, String)> = library_inputs
        .iter()
        .chain(extern_inputs.iter())
        .map(|input| {
            (
                input.path.to_string_lossy().into_owned(),
                input.display.clone(),
            )
        })
        .collect();
    // The reference creates the output file before linking, so a link-phase
    // failure like `PartialExterns` still leaves an (empty) output behind
    // while load-phase failures leave none. The caller owns the write
    // (sentinel [`PARTIAL_EXTERNS`]): the path is per-target in
    // multi-target mode, where this build may be a cached template.
    if swc_inputs::check_partial_externs(
        libpath.as_ref(),
        &displays,
        &extern_symbols,
        stderr,
        records,
    )
    .is_err()
    {
        return Err(ExitCode::from(PARTIAL_EXTERNS));
    }
    link_libraries.extend(extra_swc_paths);
    Ok((libpath, link_libraries, link_externs))
}
