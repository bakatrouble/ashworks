//! Extra `mxmlc` flags for the link-swc area: library-path semantics,
//! externs/includes, RSL lists, frames, benchmark and resource bundles.
//!
//! Java counterparts: `flex2.tools.CommandLineConfiguration` (`-compiler.*`,
//! `-externs`, `-includes`, `-include-resource-bundles`, `-benchmark`,
//! `-runtime-shared-libraries`, `-resource-bundle-list`,
//! `-keep-generated-actionscript`, `-include-inheritance-dependencies-only`,
//! `FramesConfiguration.cfgFrame`). All fields are additive: `None`/empty
//! means "flag absent", so layering falls through to the config.

use clap::Parser;

/// Flattened link-swc flags (keeps `args.rs` under the layout line cap).
#[derive(Debug, Default, Parser)]
pub(crate) struct SwcFlags {
    /// Extra SWC library paths (Java `-compiler.library-path+=…`), repeatable.
    #[arg(long = "compiler.library-path", value_name = "swc-or-dir")]
    pub(crate) compiler_library_path: Vec<String>,

    /// SWCs to force-load at link (`-compiler.include-libraries`, alias
    /// `-include-libraries`); unreadable entries fail at config commit.
    #[arg(
        long = "compiler.include-libraries",
        alias = "include-libraries",
        value_name = "library"
    )]
    pub(crate) compiler_include_libraries: Vec<String>,

    /// Extern SWCs (type-check only, Java `-compiler.external-library-path`).
    #[arg(long = "compiler.external-library-path", value_name = "swc-or-dir")]
    pub(crate) compiler_external_library_path: Vec<String>,

    /// Extra source-path entries (Java `-compiler.source-path+=…`).
    #[arg(long = "compiler.source-path", value_name = "path")]
    pub(crate) compiler_source_path: Vec<String>,

    /// Services config (Java `-compiler.services+=…`).
    #[arg(long = "compiler.services", value_name = "filename")]
    pub(crate) compiler_services: Vec<String>,

    /// Extra namespace→manifest mappings
    /// (Java `-compiler.namespaces.namespace+=uri,manifest`).
    #[arg(long = "compiler.namespaces.namespace", value_name = "uri,manifest")]
    pub(crate) compiler_namespaces_namespace: Vec<String>,

    /// MXML compatibility version (Java
    /// `-compiler.mxml.compatibility-version=…`, e.g. `3.0.0`).
    #[arg(long = "compiler.mxml.compatibility-version", value_name = "version")]
    pub(crate) compiler_mxml_compatibility_version: Option<String>,

    /// Mobile SWF flag (Java `-compiler.mobile`, default false).
    /// `require_equals` keeps a bare flag from eating the file-spec as its
    /// value (the reference never takes space-separated bool values).
    #[arg(
        long = "compiler.mobile",
        value_name = "bool",
        num_args = 0..=1,
        default_missing_value = "true",
        require_equals = true
    )]
    pub(crate) compiler_mobile: Option<bool>,

    /// Extra AS3 metadata to keep (Java `-compiler.keep-as3-metadata+=…`).
    #[arg(long = "compiler.keep-as3-metadata", value_name = "name")]
    pub(crate) compiler_keep_as3_metadata: Vec<String>,

    /// Extern class list (Java `-externs=…`, comma-separated, repeatable).
    #[arg(long = "externs", value_name = "classname")]
    pub(crate) externs: Vec<String>,

    /// Forced-include class list (Java `-includes=…`, mxmlc spelling of
    /// compc `-include-classes`), comma-separated, repeatable.
    #[arg(long = "includes", value_name = "classname")]
    pub(crate) includes: Vec<String>,

    /// Only pull inheritance dependencies (Java
    /// `-include-inheritance-dependencies-only`, default false).
    /// `require_equals` keeps a bare flag from eating the file-spec as its
    /// value (the reference never takes space-separated bool values).
    #[arg(
        long = "include-inheritance-dependencies-only",
        value_name = "bool",
        num_args = 0..=1,
        default_missing_value = "true",
        require_equals = true
    )]
    pub(crate) include_inheritance_dependencies_only: Option<bool>,

    /// Bundles to include (Java `-include-resource-bundles=…`).
    #[arg(long = "include-resource-bundles", value_name = "bundle")]
    pub(crate) include_resource_bundles: Vec<String>,

    /// Write the resource-bundle list here (Java `-resource-bundle-list`).
    #[arg(long = "resource-bundle-list", value_name = "filename")]
    pub(crate) resource_bundle_list: Option<String>,

    /// Print benchmark timings (Java `-benchmark`, default false).
    /// `require_equals` keeps a bare flag from eating the file-spec as its
    /// value (the reference never takes space-separated bool values).
    #[arg(
        long = "benchmark",
        value_name = "bool",
        num_args = 0..=1,
        default_missing_value = "true",
        require_equals = true
    )]
    pub(crate) benchmark: Option<bool>,

    /// Runtime-shared-library URLs without an associated SWC (Java
    /// `-runtime-shared-libraries=…`, comma-separated).
    #[arg(long = "runtime-shared-libraries", value_name = "rsl-url,...")]
    pub(crate) runtime_shared_libraries: Vec<String>,

    /// Keep generated ActionScript (Java `-keep-generated-actionscript`).
    /// `require_equals` keeps a bare flag from eating the file-spec as its
    /// value (the reference never takes space-separated bool values).
    #[arg(
        long = "keep-generated-actionscript",
        value_name = "bool",
        num_args = 0..=1,
        default_missing_value = "true",
        require_equals = true
    )]
    pub(crate) keep_generated_actionscript: Option<bool>,

    /// ASC lint warnings (`-show-actionscript-warnings`, alias for
    /// `compiler.show-actionscript-warnings`).
    #[arg(
        long = "show-actionscript-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) show_actionscript_warnings: Option<bool>,

    /// Dotted spelling of the flag above.
    #[arg(
        long = "compiler.show-actionscript-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_show_actionscript_warnings: Option<bool>,

    /// Binding-extension warnings (`-show-binding-warnings`, alias for
    /// `compiler.show-binding-warnings`).
    #[arg(
        long = "show-binding-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) show_binding_warnings: Option<bool>,

    /// Dotted spelling of the flag above.
    #[arg(
        long = "compiler.show-binding-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_show_binding_warnings: Option<bool>,

    /// Dotted `compiler.*`/alias flags (see `dotted.rs`).
    #[command(flatten)]
    pub(crate) dotted: super::dotted::DottedFlags,
}

/// First readable `-compiler.services` document, transformed for the
/// FlexInit services block (`None` when no file reads or parses).
pub(crate) fn services_config(
    values: &[String],
) -> Option<flex_compiler_core::generated::ServicesConfig> {
    values
        .iter()
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .find_map(|piece| std::fs::read_to_string(piece).ok())
        .and_then(|content| flex_compiler_core::generated::services_block(&content))
}

/// `-includes` pieces: comma-split, trimmed, non-empty (forced link
/// roots and PreLink harvest roots alike).
pub(crate) fn include_class_list(includes: &[String]) -> Vec<String> {
    includes
        .iter()
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(str::to_string)
        .collect()
}
