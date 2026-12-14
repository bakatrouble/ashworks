//! Compile-time SWC side assembly: framework seeding plus CLI/config
//! library-path loading with reference diagnostics.
//!
//! Mirrors the `CompilerSwcContext.load` slice the linker needs: framework
//! `libs/` seeding, CLI/config `-compiler.library-path` entries (reference
//! `SwcNotLoaded` diagnostics, exit 1), locale RB SWCs, `{locale}` entries,
//! theme and RSL SWCs, and the partial-externs gate.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_compiler_core::{SwcLibpath, SymbolTable};
use flex_config::{FlexConfig, TokenContext};

use crate::cli::args::Args;
use crate::cli::framework;
use crate::staging::ExtraConfig;
use crate::staging::paths;
use crate::staging::swc_inputs;

/// Effective target-player version (CLI wins, else the resolved config).
fn player_version<'a>(args: &'a Args, config: &'a FlexConfig) -> &'a str {
    args.target_player
        .as_deref()
        .unwrap_or(&config.target_player.value)
}

/// Seed the target player's globals (`libs/player/{version}/playerglobal.swc`)
/// into the driver symbol table, mirroring the reference `CompilerSwcContext`
/// (extern linkage: type-check visible, never linked). Member tables resolve
/// inherited player members off these definitions; without them every
/// cross-file member check misfires. Missing/unreadable player trees are
/// not fatal (hermetic runs).
fn seed_player_symbols(
    libpath: &mut flex_compiler_core::SwcLibpath,
    symbols: &mut SymbolTable,
    tokens: &TokenContext,
    version: &str,
) {
    // The emitter's superclass chains prefer this player version.
    flex_compiler_core::abc_emit::note_target_player(version);
    let swc = Path::new(&tokens.flexlib)
        .join("libs")
        .join("player")
        .join(version)
        .join("playerglobal.swc");
    if !swc.is_file() {
        return;
    }
    if libpath.load_one(&swc).is_ok() {
        libpath.seed_symbols(symbols);
    }
}

/// Loaded SWC side: the driver libpath plus library-linkage and
/// extern-linkage link-side paths.
pub(crate) type SwcSide = (Option<SwcLibpath>, Vec<PathBuf>, Vec<PathBuf>);

/// Compile-time SWC side: framework `libs/` seeding (unchanged), plus
/// CLI/config `-compiler.library-path` entries (reference `SwcNotLoaded`
/// diagnostics, exit 1), locale RB SWCs (`locale/{locale}`, i.e. the
/// expanded config `library-path` entry), `{locale}`-carrying library-path
/// entries, theme SWCs, and RSL SWCs (statically linked — the SDK default).
/// Returns the seeded libpath plus the library-linkage and extern-linkage
/// link-side SWC paths.
#[allow(
    clippy::too_many_arguments,
    reason = "staging threads config, CLI and locale state; a request struct would churn every caller"
)]
pub(crate) fn load_swc_side(
    target: &str,
    tokens: &TokenContext,
    args: &Args,
    config: &FlexConfig,
    extra: &ExtraConfig,
    config_texts: &[String],
    locales: &[String],
    theme_swcs: Vec<PathBuf>,
    symbols: &mut SymbolTable,
    stderr: &mut dyn std::fmt::Write,
) -> Result<SwcSide, ExitCode> {
    let mut libpath = framework::seed_framework_symbols(symbols, tokens);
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
            || !args.runtime_shared_library_path.is_empty()
            || !library_inputs.is_empty()
            || !extern_inputs.is_empty())
    {
        libpath = Some(SwcLibpath::default());
    }
    let mut extra_swc_paths: Vec<PathBuf> = theme_swcs;
    extra_swc_paths.extend(framework::rsl_swc_paths(&extra.rsls, &tokens.flexlib));
    extra_swc_paths.extend(framework::rsl_swc_paths(
        &framework::parse_cli_rsls(&args.runtime_shared_library_path),
        &tokens.flexlib,
    ));
    if let Some(libpath) = libpath.as_mut() {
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
    let (mut link_libraries, link_externs) =
        swc_inputs::load_library_inputs(&mut libpath, &library_inputs, &extern_inputs, stderr)?;
    if let Some(libpath) = libpath.as_mut() {
        libpath.seed_symbols(symbols);
        // Player globals for member resolution (extern visibility, never
        // linked): without the target player's definitions, inherited
        // player members have no resolvable base. The reference only
        // puts playerglobal on the external path when a loaded config
        // declares it (the default `flex-config.xml` does; an explicit
        // `-load-config` chain replacing the defaults without declaring
        // it leaves `Object` undefined), so the unconditional seed is
        // skipped exactly in that replaced-defaults case.
        let replaced_defaults = !args.load_config.is_empty() && !args.load_config_append();
        let declares_playerglobal =
            library_inputs
                .iter()
                .chain(extern_inputs.iter())
                .any(|input| {
                    input
                        .path
                        .file_name()
                        .is_some_and(|name| name == "playerglobal.swc")
                });
        if !replaced_defaults || declares_playerglobal {
            seed_player_symbols(libpath, symbols, tokens, player_version(args, config));
        }
    }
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
    // while load-phase failures leave none.
    if swc_inputs::check_partial_externs(libpath.as_ref(), &displays, &extern_symbols, stderr)
        .is_err()
    {
        let output = match &config.output {
            Some(tracked) => tracked.value.clone(),
            None => Path::new(target)
                .with_extension("swf")
                .to_string_lossy()
                .into_owned(),
        };
        let _ = std::fs::write(&output, []);
        return Err(ExitCode::from(1));
    }
    link_libraries.extend(extra_swc_paths);
    Ok((libpath, link_libraries, link_externs))
}
