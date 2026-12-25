//! Library-path staging for the link-swc area: CLI `-compiler.library-path`
//! and `-compiler.external-library-path` plus the config `<library-path>`
//! entries, loaded into the driver `SwcLibpath` and the link-side SWC set.
//!
//! Java counterparts: `CompilerSwcContext.load` (library vs extern linkage),
//! `SwcCache.getSwc` fault wrapping (`SwcNotLoaded(file.getName(), cause)`
//! → `Error: unable to load SWC {base}: {cause}`, exit 1), and `Swc`'s
//! `OldVersion` compiler warning (`Warning: {swc} version {swcVer} is
//! incompatible with compiler version {compilerVer}.`, exit 0).
//!
//! Load order is CLI entries first, then the config entries (mirroring the
//! CLI-on-top layering); `{locale}` config entries stay owned by the locale
//! loader. Missing entries are skipped quietly;
//! unreadable ones fail the compile like the reference.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity, SwcLibpath};

use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

pub use super::config_entries::config_external_entries;
pub(crate) use super::config_entries::{
    config_include_entries, has_config_external_library_declaration,
};
use super::paths::resolve_entry;
use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

/// One resolved library-path entry: the display path plus its file/dir.
#[derive(Debug, Clone)]
pub(crate) struct LibraryInput {
    /// Resolved path as displayed (absolute, so harness `<WORKDIR>` masking
    /// matches the reference's absolute `archive.getLocation()`).
    pub display: String,
    /// File or directory on disk.
    pub path: PathBuf,
}

/// Sorted unique-absolute display path for diagnostics.
fn absolute_display(resolved: &str) -> String {
    let path = Path::new(resolved);
    if path.is_absolute() {
        return resolved.to_string();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path).to_string_lossy().into_owned(),
        Err(_) => resolved.to_string(),
    }
}

/// Basename for the `SwcNotLoaded` location (Java `file.getName()`).
fn basename_of(display: &str) -> &str {
    Path::new(display)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(display)
}

/// Raw CLI + config library-path entries in load order (CLI first).
/// Comma lists split per value like the other multi-value CLI flags;
/// `{locale}` config entries are skipped (the locale loader owns them).
#[expect(
    clippy::cognitive_complexity,
    reason = "library/extern/include input order mirrors sequential FileConfigurator passes; one push closure drives all sources"
)]
pub(crate) fn collect_library_inputs(
    args: &MxmlcArgs,
    config: &FlexConfig,
    flexlib: &str,
    config_texts: &[String],
    player: &str,
) -> (Vec<LibraryInput>, Vec<LibraryInput>) {
    let homes = super::env::runtime_homes(flexlib);
    let mut library: Vec<LibraryInput> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut push = |raw: &str, out: &mut Vec<LibraryInput>| {
        // Java `expandTokens` runs over CLI and config path lists alike
        // (`{airHome}` / `{playerglobalHome}` / target-player tokens).
        let expanded = super::config_entries::expand_runtime_player_tokens(raw, player, &homes);
        let resolved = resolve_entry(&expanded, flexlib);
        let display = absolute_display(&resolved);
        if seen.contains(&display) {
            return;
        }
        seen.push(display.clone());
        // Store the absolute display path: the reference reports
        // `archive.getLocation()` (absolute), and the cache key, link-side
        // paths and diagnostics all share it.
        let path = PathBuf::from(&display);
        if Path::new(&resolved).is_file() || Path::new(&resolved).is_dir() {
            out.push(LibraryInput { display, path });
        }
    };
    let mut cli_extern: Vec<LibraryInput> = Vec::new();
    for value in &args.paths.compiler_library_path {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut library);
            }
        }
    }
    for value in &args.paths.compiler_external_library_path {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut cli_extern);
            }
        }
    }
    // Config `<external-library-path>` (the SDK's `playerglobal.swc`):
    // type-check-only, after the CLI externals.
    for entry in config_external_entries(config_texts, flexlib, player) {
        for piece in entry.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut cli_extern);
            }
        }
    }
    for entry in &config.compiler.library_path.value {
        if entry.contains("{locale}") {
            continue;
        }
        for piece in entry.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut library);
            }
        }
    }
    // `-compiler.include-libraries` (CLI + config `<include-libraries>`):
    // `CompilerSwcContext.load` joins the include group into the linkable
    // `swcGroup` (`CompilerSwcContext.java:105-114`) — the defs are forced
    // roots in `keep_config_for`, so the SWCs must load link-side here.
    for value in &args.swc_rsl.compiler_include_libraries {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut library);
            }
        }
    }
    for entry in config_include_entries(config_texts, flexlib) {
        for piece in entry.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push(piece, &mut library);
            }
        }
    }
    (library, cli_extern)
}

/// Load library-path inputs into the driver libpath: seeds symbols and
/// collects link-side paths plus the extern-linkage ones. Failures are
/// reference-shaped (`Error: unable to load SWC {base}: {cause}`, exit 1);
/// newer-than-compiler SWCs add a `Warning:` line and keep compiling.
pub(crate) fn load_library_inputs(
    libpath: &mut Option<SwcLibpath>,
    inputs: &[LibraryInput],
    extern_inputs: &[LibraryInput],
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(Vec<PathBuf>, Vec<PathBuf>), ExitCode> {
    if libpath.is_none() && (!inputs.is_empty() || !extern_inputs.is_empty()) {
        *libpath = Some(SwcLibpath::default());
    }
    let mut link_paths: Vec<PathBuf> = Vec::new();
    let mut extern_paths: Vec<PathBuf> = Vec::new();
    for input in inputs {
        load_input(libpath, input, &mut link_paths, stderr, records)?;
    }
    for input in extern_inputs {
        load_input(libpath, input, &mut extern_paths, stderr, records)?;
    }
    Ok((link_paths, extern_paths))
}

/// Load one resolved input: reference-shaped faults (`SwcNotLoaded`, exit
/// 1), the `OldVersion` warning (exit 0), then record the link-side path.
fn load_input(
    libpath: &mut Option<SwcLibpath>,
    input: &LibraryInput,
    link_paths: &mut Vec<PathBuf>,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(), ExitCode> {
    let base = basename_of(&input.display);
    // The error the reference wraps in `SwcNotLoaded`: the location is
    // the basename, the cause carries the full path.
    if let Err(cause) = load_single(libpath, &input.path) {
        let block = DiagnosticBlock::pathless_error(format!("unable to load SWC {base}: {cause}"))
            .with_code(ReportedCode::Config);
        let _ = write!(stderr, "{}", block.render());
        collect_block(records, &block);
        return Err(ExitCode::from(1));
    }
    if let Some(version_warning) = check_lib_version(libpath.as_ref(), &input.path, &input.display)
    {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Warning,
            format!(
                "{} version {} is incompatible with compiler version {}.",
                version_warning.display,
                version_warning.version,
                ash_swc::COMPILER_LIB_VERSION
            ),
        )
        .with_code(ReportedCode::Config);
        let _ = writeln!(stderr, "{}", block.render());
        collect_block(records, &block);
    }
    if !link_paths.contains(&input.path) {
        link_paths.push(input.path.clone());
    }
    Ok(())
}

/// Load one file/dir into the libpath, returning the reference cause text.
fn load_single(libpath: &mut Option<SwcLibpath>, path: &Path) -> Result<(), String> {
    let libpath = libpath
        .as_mut()
        .ok_or_else(|| "no library path".to_string())?;
    match libpath.load_one(path) {
        Ok(()) => Ok(()),
        Err(fault) => Err(render_cache_fault(&fault, path)),
    }
}

/// Render a [`ash_swc::CacheError`] as the reference `SwcNotLoaded` cause:
/// catalog faults pass through, missing exploded catalogs read as
/// `CatalogNotFound`, everything else is already reference-shaped.
fn render_cache_fault(fault: &ash_swc::CacheError, path: &Path) -> String {
    match fault {
        ash_swc::CacheError::Archive(_) => fault.to_string(),
        ash_swc::CacheError::NotFound(missing) => {
            if missing.ends_with(ash_swc::CATALOG_XML) || path.is_dir() {
                "could not find catalog.xml within the SWC.".to_string()
            } else {
                fault.to_string()
            }
        }
    }
}

/// `Swc.OldVersion` compiler warning for SWCs newer than the compiler's
/// library version (`swc.Swc.OldVersion=${swc} version ${swcVer} is
/// incompatible with compiler version ${compilerVer}.`, exit 0).
struct VersionWarning {
    display: String,
    version: String,
}

fn check_lib_version(
    libpath: Option<&SwcLibpath>,
    path: &Path,
    display: &str,
) -> Option<VersionWarning> {
    let cached = libpath?.cache_location(&path.to_string_lossy())?;
    let swc_version = cached.catalog.versions.lib_version.clone()?;
    if ash_swc::is_newer_lib_version(Some(swc_version.as_str())) {
        Some(VersionWarning {
            display: display.to_string(),
            version: swc_version,
        })
    } else {
        None
    }
}

/// Effective extern symbol set: CLI `-externs` plus config `<externs><symbol>`
/// entries (both folds accepted, like `SwcLibpath::lookup_def`).
pub(crate) fn collect_extern_symbols(args: &MxmlcArgs, config_texts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in &args.swc_rsl.externs {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !out.contains(&piece.to_string()) {
                out.push(piece.to_string());
            }
        }
    }
    for text in config_texts {
        for symbol in extern_symbols_in(text) {
            if !out.contains(&symbol) {
                out.push(symbol);
            }
        }
    }
    out
}

/// `<symbol>` values inside `<externs>` blocks (shared quick-xml
/// section scan, same shape as the other config extras).
fn extern_symbols_in(text: &str) -> Vec<String> {
    let stripped = super::config::strip_xml_comments(text);
    let mut out = Vec::new();
    for block in ash_config::xml_scan::section_blocks(&stripped, "externs") {
        out.extend(super::config::tag_values(&stripped[block.body], "symbol"));
    }
    out
}

/// `DependencyWalker` partial-externs gate (`LinkerException_en`:
/// `PartialExternsException=Inconsistant linkage in ${script} -
/// '${external}' is marked as extern, but '${symbol}' is not.`, exit 1).
///
/// For every script of every loaded library-path SWC (sorted for a stable
/// first error): when the first extern-marked def (catalog order) is
/// followed by a non-extern def, the compile fails with the script rendered
/// as `{swc-location}({sorted defs})`, like the reference linkable name.
pub(crate) fn check_partial_externs(
    libpath: Option<&SwcLibpath>,
    display_for_location: &[(String, String)],
    externs: &[String],
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(), ExitCode> {
    if externs.is_empty() {
        return Ok(());
    }
    let extern_set: Vec<String> = externs
        .iter()
        .map(|e| ash_ids::QName::parse_any(e).colon().to_string())
        .collect();
    let is_extern = |def: &str| {
        extern_set
            .iter()
            .any(|e| e == def || e == &ash_ids::QName::parse_any(def).colon().to_string())
    };
    let Some(libpath) = libpath else {
        return Ok(());
    };
    let mut locations: Vec<&(String, String)> = display_for_location.iter().collect();
    locations.sort();
    for (location, display) in locations {
        let Some(cached) = libpath.cache_location(location) else {
            continue;
        };
        let mut library_paths: Vec<&String> = cached.catalog.libraries.keys().collect();
        library_paths.sort();
        for library_path in library_paths {
            let Some(library) = cached.catalog.libraries.get(library_path) else {
                continue;
            };
            let mut scripts: Vec<_> = library.scripts.iter().collect();
            scripts.sort_by(|a, b| a.name.cmp(&b.name));
            for script in scripts {
                let mut external: Option<&String> = None;
                for def in &script.defs {
                    if is_extern(def) {
                        external = Some(def);
                    } else if let Some(first) = external {
                        let mut defs = script.defs.clone();
                        defs.sort();
                        let block = DiagnosticBlock::pathless_error(format!(
                            "Inconsistant linkage in {display}({}) - '{first}' is marked as extern, but '{def}' is not.",
                            defs.join(", ")
                        ))
                        .with_code(ReportedCode::Link);
                        let _ = write!(stderr, "{}", block.render());
                        collect_block(records, &block);
                        return Err(ExitCode::from(1));
                    }
                }
            }
        }
    }
    Ok(())
}
