//! `drive_keep_config`: PreLink/adapter kept-write config construction
//! (extracted from `drive.rs` for the layout bound).

use flex_compiler_core::generated::PreLinkConfig;

/// Shared PreLink/adapter kept-write config (resolved keep flag + dir).
pub(crate) fn keep_config_for(
    request: &super::compile::CompileRequest<'_>,
    keep_generated: bool,
    generated_dir: std::path::PathBuf,
    rsl_links: &[flex_linker::RslLink],
    runtime_urls: &[String],
) -> PreLinkConfig {
    PreLinkConfig {
        keep_generated,
        generated_dir: Some(generated_dir),
        include_classes: super::swc_flags::include_class_list(&request.args.swc.includes),
        services: super::swc_flags::services_config(&request.args.swc.compiler_services),
        // Loader `cdRsls`/`placeholderRsls` rows (required flags are
        // marked at harvest time from unit contributions).
        rsls: rsl_links
            .iter()
            .map(|link| flex_compiler_core::generated::PreLinkRsl {
                swc: link.swc.clone(),
                url: link.rsl_url.clone(),
                policy_file_url: link.policy_file_url.clone(),
                digest: link.digest.clone(),
                signed: link.signed,
                required: false,
            })
            .collect(),
        // Bare `-runtime-shared-libraries` URLs (loader `rsls` entry).
        runtime_urls: runtime_urls.to_vec(),
        // Effective compatibility version (mirrors `swc_version_check`
        // defaulting): the loader's `FlexVersion` string and the
        // payload compat gates read this field.
        compatibility_version: Some(
            request
                .args
                .swc
                .compiler_mxml_compatibility_version
                .clone()
                .unwrap_or_else(|| "4.16.0".to_string()),
        ),
        // Forced by the new generated-FlexInit debug field: the
        // `-compiler.debug` flag governs Java's remote-alias traces.
        debug: request.config.compiler.debug.value,
        ..PreLinkConfig::default()
    }
}
