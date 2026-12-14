//! `drive_keep_config`: PreLink/adapter kept-write config construction
//! (extracted from `drive.rs` for the layout bound).

use flex_compiler_core::codegen::{DEFAULT_COMPATIBILITY_VERSION, PreLinkConfig};

/// Shared PreLink/adapter kept-write config (resolved keep flag + dir).
pub(crate) fn keep_config_for(
    request: &super::compile::CompileRequest<'_>,
    keep_generated: bool,
    generated_dir: std::path::PathBuf,
    rsl_links: &[flex_linker::RslLink],
    runtime_urls: &[String],
    frames: &[crate::staging::FrameEntry],
    theme_files: &[std::path::PathBuf],
) -> PreLinkConfig {
    // Effective compatibility version (see the field comment below).
    let compatibility_version = request
        .args
        .swc
        .compiler_mxml_compatibility_version
        .clone()
        .unwrap_or_else(|| DEFAULT_COMPATIBILITY_VERSION.to_string());
    // Theme sheets for the `_Styles` body (Java `Mxmlc.java:186`
    // `addThemeCssFiles` → `StylesContainer.loadDefaultStyles`).
    let theme_sheets = crate::staging::theme_sheets::theme_sheet_texts(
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
        include_classes: super::swc_flags::include_class_list(&request.args.swc.includes),
        services: super::swc_flags::services_config(&request.args.swc.compiler_services),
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
            .swc
            .dotted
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
        // when no root-attribute preloader wins.
        compiler_preloader: request.args.swc.dotted.compiler_preloader.clone(),
        // `-externs` class names (`PreLink.processResourceBundleNames`
        // external arm, `flex2/tools/PreLink.java:848-865`): fold the
        // comma-separated values like `collect_extern_symbols`.
        externs: request
            .args
            .swc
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
