//! `drive_keep_config`: PreLink/adapter kept-write config construction
//! (extracted from `drive.rs` for the layout bound).

use flex_compiler_core::codegen::{DEFAULT_COMPATIBILITY_VERSION, PreLinkConfig};

/// Every catalog def (colon form) of each
/// `-compiler.include-libraries` SWC (CLI and config-file entries;
/// unreadable entries stay silent here — existence was already
/// validated at config commit). Mirrors the include-group script map
/// (`CompilerSwcContext.java:105-114`).
pub(crate) fn include_library_defs(request: &super::compile::CompileRequest<'_>) -> Vec<String> {
    let mut pieces: Vec<String> = request
        .args
        .swc_rsl
        .compiler_include_libraries
        .iter()
        .flat_map(|value| value.split(',').map(str::to_string))
        .collect();
    pieces.extend(crate::mxmlc::staging::swc_inputs::config_include_entries(
        request.config_texts,
        &request.tokens.flexlib,
    ));
    let mut defs = Vec::new();
    for piece in &pieces {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let resolved = crate::mxmlc::staging::paths::resolve_entry(piece, &request.tokens.flexlib);
        let Ok(archive) = flex_swc::SwcArchive::open(std::path::Path::new(&resolved)) else {
            continue;
        };
        let Ok(catalog) = archive.parse_catalog() else {
            continue;
        };
        for library in catalog.libraries.values() {
            for script in &library.scripts {
                defs.extend(script.defs.iter().cloned());
            }
        }
    }
    defs
}

/// Forced root defs (`CompilerSwcContext.load:105-114`): `-includes`
/// class names plus every catalog def of each
/// `-compiler.include-libraries` SWC, dotted for the PreLink harvest.
/// `-includes` pieces: comma-split, trimmed, non-empty (forced link
/// roots and PreLink harvest roots alike).
fn include_class_list(includes: &[String]) -> Vec<String> {
    includes
        .iter()
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(str::to_string)
        .collect()
}

/// First readable `-compiler.services` document, transformed for the
/// FlexInit services block (`None` when no file reads or parses).
fn services_config(values: &[String]) -> Option<flex_compiler_core::codegen::ServicesConfig> {
    values
        .iter()
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .find_map(|piece| std::fs::read_to_string(piece).ok())
        .and_then(|content| flex_compiler_core::codegen::services_block(&content))
}

fn include_root_classes(request: &super::compile::CompileRequest<'_>) -> Vec<String> {
    let mut classes = include_class_list(&request.args.swc_rsl.includes);
    classes.extend(
        include_library_defs(request)
            .into_iter()
            .map(|def| def.replace(':', ".")),
    );
    classes
}

/// Shared PreLink/adapter kept-write config (resolved keep flag + dir).
#[expect(
    clippy::too_many_arguments,
    reason = "one kept-config builder over the staged compile inputs"
)]
pub(crate) fn keep_config_for(
    request: &super::compile::CompileRequest<'_>,
    keep_generated: bool,
    generated_dir: std::path::PathBuf,
    rsl_links: &[flex_linker::RslLink],
    runtime_urls: &[String],
    frames: &[crate::mxmlc::staging::FrameEntry],
    theme_files: &[std::path::PathBuf],
    config_preloader: Option<&str>,
) -> PreLinkConfig {
    // Effective compatibility version (see the field comment below).
    let compatibility_version = request
        .args
        .compiler
        .compiler_mxml_compatibility_version
        .clone()
        .unwrap_or_else(|| DEFAULT_COMPATIBILITY_VERSION.to_string());
    // Theme sheets for the `_Styles` body (Java `Mxmlc.java:186`
    // `addThemeCssFiles` → `StylesContainer.loadDefaultStyles`).
    let theme_sheets = crate::mxmlc::staging::theme_sheets::theme_sheet_texts(
        theme_files,
        Some(compatibility_version.as_str()),
    );
    PreLinkConfig {
        keep_generated,
        generated_dir: Some(generated_dir),
        // Strict `-frames.frame` entries surface in the loader `info()`
        // map (the reference codegenModuleFactory emits `frames: {...}`).
        frames: frames
            .iter()
            .map(|frame| {
                flex_compiler_core::codegen::FrameInfo::new(
                    frame.label.clone(),
                    frame.classes.clone(),
                )
            })
            .collect(),
        include_classes: include_root_classes(request),
        services: services_config(&request.args.paths.compiler_services),
        // Loader `cdRsls`/`placeholderRsls` rows (required flags are
        // marked at harvest time from unit contributions).
        rsls: rsl_links
            .iter()
            .map(|link| flex_compiler_core::codegen::PreLinkRsl {
                swc: link.swc.clone(),
                url: link.rsl_url.clone(),
                policy_file_url: link.policy_file_url.clone(),
                digest: link.digest.clone(),
                signed: link.signed,
                required: false,
            })
            .collect(),
        // `-rsl-domain=swc,domain` (Java alias of
        // `runtime-shared-library-settings.application-domain`,
        // `Configuration.java:214`). Validated in `check_rsl_domain`; the
        // loader resolves the override by SWC path with
        // `rsl_application_domain` (default `"default"`).
        rsl_application_domains: request
            .args
            .swc_rsl
            .rsl_domain
            .iter()
            .filter_map(|value| value.split_once(','))
            .map(|(swc, domain)| (swc.trim().to_string(), domain.trim().to_string()))
            .collect(),
        // Bare `-runtime-shared-libraries` URLs (loader `rsls` entry).
        runtime_urls: runtime_urls.to_vec(),
        // Effective compatibility version: the loader's `FlexVersion`
        // string and the payload compat gates read this field. Absent flag
        // falls back to the reference code default from `MxmlConfiguration`
        // (`major = LATEST_MAJOR_VERSION` 4, `minor = LATEST_MINOR_VERSION` 16,
        // `revision = 0` → `"4.16.0"`), emitted by `PreLink` when the version
        // is not `CURRENT_VERSION` (`MxmlConfiguration.java:70-75,103-106`;
        // `PreLink.java:1810-1825`). No config file sets it.
        compatibility_version: Some(compatibility_version),
        // `-compiler.preloader` (`PreLink.getPreloaderClass` arm 2,
        // `flex2/tools/PreLink.java:2116-2122`): the loader resolves it
        // when no root-attribute preloader wins. The CLI flag layers
        // over the config `<preloader>` element (airmobile preset).
        compiler_preloader: request
            .args
            .dotted
            .compiler_preloader
            .clone()
            .or_else(|| config_preloader.map(str::to_string)),
        // `-externs` class names (`PreLink.processResourceBundleNames`
        // external arm, `flex2/tools/PreLink.java:848-865`): fold the
        // comma-separated values like `collect_extern_symbols`.
        externs: request
            .args
            .swc_rsl
            .externs
            .iter()
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .filter(|piece| !piece.is_empty())
            .map(str::to_string)
            .collect(),
        theme_sheets,
        // Forced by the new generated-FlexInit debug field: the
        // `-compiler.debug` flag governs Java's remote-alias traces.
        debug: request.config.compiler.debug.value,
        ..PreLinkConfig::default()
    }
}
