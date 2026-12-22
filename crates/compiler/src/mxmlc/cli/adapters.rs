//! Adapter construction for one compile run: CLI/config flags mapped
//! onto the flex-compiler-core sub-compiler adapters.

use crate::mxmlc::staging::config_entries::config_external_entries;
use crate::mxmlc::staging::swc_side::player_version;
use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{FxgAdapter, I18nAdapter};
use ash_prelink::codegen::PreLinkConfig;
use ash_resolve::{NamespaceManifests, SourcePath};

/// `true` when any external-library-path entry (CLI or layered config)
/// names `airglobal.swc` — Java's `cfgExternalLibraryPath` rule
/// (`CompilerConfiguration.java:804-814`, checked on the raw pathlist;
/// the expanded forms keep the same suffix): the entry equals
/// `airglobal.swc` or ends with `/airglobal.swc` or `\airglobal.swc`.
fn compiling_for_air(request: &super::compile::CompileRequest<'_>) -> bool {
    fn is_air_external(path: &str) -> bool {
        path == "airglobal.swc"
            || path.ends_with("/airglobal.swc")
            || path.ends_with("\\airglobal.swc")
    }
    let player = player_version(request.args, request.config);
    let cli_hit = request
        .args
        .paths
        .compiler_external_library_path
        .iter()
        .flat_map(|value| value.split(','))
        .any(|piece| is_air_external(piece.trim()));
    cli_hit
        || config_external_entries(request.config_texts, &request.tokens.flexlib, player)
            .iter()
            .any(|entry| is_air_external(entry))
}

pub(crate) fn configured_adapters(
    request: &super::compile::CompileRequest<'_>,
    strict: bool,
    defines: &[(String, String)],
    source_path: &SourcePath,
    keep_config: &PreLinkConfig,
    locales: &[String],
    manifests: &NamespaceManifests,
) -> (AscAdapter, MxmlAdapter, CssAdapter, FxgAdapter, I18nAdapter) {
    let keep_embed = request
        .config
        .compiler
        .keep_as3_metadata
        .value
        .iter()
        .any(|n| n == "Embed");
    let mut asc = AscAdapter::new()
        .with_strict(strict)
        .with_defines(defines.to_vec())
        .with_source_path(source_path.clone());
    asc.debug = request.config.compiler.debug.value;
    asc.omit_trace_statements = request.config.compiler.omit_trace_statements.value;
    asc.optimize = request.config.compiler.optimize.value;
    asc.keep_embed_metadata = keep_embed;
    asc.keep_generated_actionscript = keep_config.keep_generated;
    let mxml = MxmlAdapter::with_source_path(source_path.clone())
        .with_defines(defines.to_vec())
        .with_strict(strict)
        .with_keep_generated(keep_config.clone())
        .with_debug(request.config.compiler.debug.value)
        .with_optimize(request.config.compiler.optimize.value)
        .with_keep_embed_metadata(keep_embed)
        .with_show_binding_warnings(request.config.compiler.show_binding_warnings.value)
        .with_warnings(request.config.compiler.warnings.value)
        .with_compiling_for_air(compiling_for_air(request))
        .with_main_source(request.target.to_string());
    let css = CssAdapter::new()
        .with_keep_generated(keep_config.clone())
        .with_keep_embed_metadata(keep_embed)
        .with_manifests(manifests.clone())
        // `CssCompiler.parse1` compat gate (`CssCompiler.java:287-295`).
        .with_compatibility_version(
            request
                .args
                .compiler
                .compiler_mxml_compatibility_version
                .as_deref(),
        );
    let fxg = FxgAdapter::with_source_path(source_path.clone())
        .with_keep_generated(keep_config.clone())
        .with_keep_embed_metadata(keep_embed);
    let i18n = I18nAdapter::with_locales(locales.to_vec())
        .with_keep_generated(keep_config.clone())
        .with_keep_embed_metadata(keep_embed)
        // `-compiler.resource-hack` (`CompilerConfiguration.java:1502-1520`).
        .with_resource_hack(
            request
                .args
                .compiler
                .compiler_resource_hack
                .unwrap_or(false),
        )
        .with_compatibility_version(
            request
                .args
                .compiler
                .compiler_mxml_compatibility_version
                .as_deref(),
        );
    (asc, mxml, css, fxg, i18n)
}
