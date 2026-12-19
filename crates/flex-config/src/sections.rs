//! Typed sections of [`super::FlexConfig`] beyond the original
//! covered subset (FLEX-316 slice 2): every compiler-affecting
//! (`A`-category, `docs/workflow/compile-api-spike.md` §2) mxmlc
//! canonical the model did not type, grouped by the Java
//! `flex-config.xml` schema section it lives in. Defaults mirror
//! the Java field defaults (cited per field); lists default empty
//! and value-less singles default `None` (unset), like
//! [`super::FlexConfig::output`]. The pipelines still read these
//! variables from the parsed derive groups; this typing is the
//! resolved-model surface (dump-config, embedders) and changes
//! no compile behavior.

use super::{Source, Tracked};

fn tracked<T>(value: T) -> Tracked<T> {
    Tracked::new(value, Source::Defaults)
}

fn empty_list() -> Tracked<Vec<String>> {
    tracked(Vec::new())
}

/// Covered `compiler` section of `flex-config.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerSection {
    pub accessible: Tracked<bool>,
    pub strict: Tracked<bool>,
    pub as3: Tracked<bool>,
    pub es: Tracked<bool>,
    pub optimize: Tracked<bool>,
    pub omit_trace_statements: Tracked<bool>,
    pub debug: Tracked<bool>,
    pub advanced_telemetry: Tracked<bool>,
    pub show_actionscript_warnings: Tracked<bool>,
    /// `compiler.show-binding-warnings` (default true:
    /// `flex2/compiler/common/CompilerConfiguration.java:1610`; gates the
    /// `BindableFirstPassEvaluator` warnings).
    pub show_binding_warnings: Tracked<bool>,
    /// `compiler.show-deprecation-warnings` (field default false).
    pub show_deprecation_warnings: Tracked<bool>,
    /// `-warnings` master switch (`ToolsConfiguration.getWarnings`), the
    /// `ConsoleLogger` warning level: false hides every warning block.
    pub warnings: Tracked<bool>,
    pub keep_generated_actionscript: Tracked<bool>,
    /// `compiler.allow-source-path-overlap` (field default false,
    /// `CompilerConfiguration.java:436`): true skips ClasspathOverlap
    /// collection in `SourcePath.addPathElements` (`:300`).
    pub allow_source_path_overlap: Tracked<bool>,
    /// `-compiler.keep-as3-metadata` names (Java `as3metadata`; empty
    /// when unset). Layers union rather than replace.
    pub keep_as3_metadata: Tracked<Vec<String>>,
    pub locale: Tracked<Vec<String>>,
    pub library_path: Tracked<Vec<String>>,
    /// `compiler.mobile` (field default false,
    /// `CompilerConfiguration.java:1355-1377`): the target runtime is
    /// a mobile device (airmobile preset sets it; selects the FXG
    /// mobile parser profile in Java — port FXG consumption tracked
    /// in `docs/workflow/air-targets.md`).
    pub mobile: Tracked<bool>,
    /// `compiler.compress` (field default true,
    /// `CompilerConfiguration.java:702`).
    pub compress: Tracked<bool>,
    /// `compiler.doc` (field default false, `:747`).
    pub doc: Tracked<bool>,
    /// `compiler.enable-runtime-design-layers` (field default true,
    /// `:1119`).
    pub enable_runtime_design_layers: Tracked<bool>,
    /// `compiler.isolate-styles` (field default true, `:3177`).
    pub isolate_styles: Tracked<bool>,
    /// `compiler.keep-all-type-selectors` (field default false, `:969`).
    pub keep_all_type_selectors: Tracked<bool>,
    /// `compiler.keep-generated-signatures` (field default false,
    /// `:1087`).
    pub keep_generated_signatures: Tracked<bool>,
    /// `compiler.report-invalid-styles-as-warnings` (field default
    /// false, `:1655`).
    pub report_invalid_styles_as_warnings: Tracked<bool>,
    /// `compiler.show-invalid-css-property-warnings` (field default
    /// true, `:1703`).
    pub show_invalid_css_property_warnings: Tracked<bool>,
    /// `compiler.resource-hack` (field default false, `:1508`).
    pub resource_hack: Tracked<bool>,
    /// `compiler.incremental` (field default false, `:951`).
    pub incremental: Tracked<bool>,
    /// `compiler.fonts.flash-type` (field default true,
    /// `FontsConfiguration.java:96`).
    pub fonts_flash_type: Tracked<bool>,
    /// `compiler.mxml.qualified-type-selectors` (field default true,
    /// `MxmlConfiguration.java:293`).
    pub mxml_qualified_type_selectors: Tracked<bool>,
    /// `compiler.context-root` (unset by default).
    pub context_root: Option<Tracked<String>>,
    /// `compiler.actionscript-file-encoding` (unset by default).
    pub actionscript_file_encoding: Option<Tracked<String>>,
    /// `compiler.minimum-supported-version` (unset by default).
    pub minimum_supported_version: Option<Tracked<String>>,
    /// `compiler.mxml.compatibility-version` (unset by default).
    pub mxml_compatibility_version: Option<Tracked<String>>,
    /// `compiler.mxml.minimum-supported-version` (unset by default).
    pub mxml_minimum_supported_version: Option<Tracked<String>>,
    /// `compiler.signature-directory` (unset by default).
    pub signature_directory: Option<Tracked<String>>,
    /// `compiler.preloader` (unset by default).
    pub preloader: Option<Tracked<String>>,
    /// `compiler.fonts.languages.language-range` occurrences
    /// (comma-joined `lang,range...` when set from a file layer).
    pub fonts_language_range: Option<Tracked<String>>,
    /// `compiler.define` occurrences (`NAME,value` strings).
    pub define: Tracked<Vec<String>>,
    /// `compiler.source-path` entries.
    pub source_path: Tracked<Vec<String>>,
    /// `compiler.theme` entries.
    pub theme: Tracked<Vec<String>>,
    /// `compiler.namespaces.namespace` entries (`uri,manifest`).
    pub namespaces_namespace: Tracked<Vec<String>>,
    /// `compiler.services` entries.
    pub services: Tracked<Vec<String>>,
    /// `compiler.external-library-path` entries.
    pub external_library_path: Tracked<Vec<String>>,
    /// `compiler.include-libraries` entries.
    pub include_libraries: Tracked<Vec<String>>,
    /// `compiler.defaults-css-files` entries.
    pub defaults_css_files: Tracked<Vec<String>>,
    /// `compiler.fonts.local-font-paths` entries.
    pub fonts_local_font_paths: Tracked<Vec<String>>,
}

impl CompilerSection {
    /// Baked-in defaults for the `compiler` section.
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            accessible: tracked(false),
            strict: tracked(true),
            as3: tracked(true),
            es: tracked(false),
            optimize: tracked(true),
            omit_trace_statements: tracked(true),
            debug: tracked(false),
            advanced_telemetry: tracked(false),
            show_actionscript_warnings: tracked(true),
            show_binding_warnings: tracked(true),
            // `CompilerConfiguration.showDeprecationWarnings` field
            // default is false.
            show_deprecation_warnings: tracked(false),
            warnings: tracked(true),
            // Java's field default is true, but the shipped
            // `flex-config.xml` pins it false (the effective
            // reference behavior); hermetic default follows suit.
            keep_generated_actionscript: tracked(false),
            allow_source_path_overlap: tracked(false),
            keep_as3_metadata: tracked(Vec::new()),
            locale: tracked(vec!["en_US".to_string()]),
            library_path: tracked(Vec::new()),
            mobile: tracked(false),
            compress: tracked(true),
            doc: tracked(false),
            enable_runtime_design_layers: tracked(true),
            isolate_styles: tracked(true),
            keep_all_type_selectors: tracked(false),
            keep_generated_signatures: tracked(false),
            report_invalid_styles_as_warnings: tracked(false),
            show_invalid_css_property_warnings: tracked(true),
            resource_hack: tracked(false),
            incremental: tracked(false),
            fonts_flash_type: tracked(true),
            mxml_qualified_type_selectors: tracked(true),
            context_root: None,
            actionscript_file_encoding: None,
            minimum_supported_version: None,
            mxml_compatibility_version: None,
            mxml_minimum_supported_version: None,
            signature_directory: None,
            preloader: None,
            fonts_language_range: None,
            define: empty_list(),
            source_path: empty_list(),
            theme: empty_list(),
            namespaces_namespace: empty_list(),
            services: empty_list(),
            external_library_path: empty_list(),
            include_libraries: empty_list(),
            defaults_css_files: empty_list(),
            fonts_local_font_paths: empty_list(),
        }
    }
}

/// Movie defaults (top-level `default-*` / `use-network` elements;
/// Java `Configuration` vars).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieDefaultsSection {
    /// `use-network` (field default true).
    pub use_network: Tracked<bool>,
    /// `default-size` width/height pair (unset by default).
    pub default_size: Option<Tracked<Vec<String>>>,
    /// `default-background-color` (unset by default).
    pub default_background_color: Option<Tracked<String>>,
    /// `default-frame-rate` (unset by default).
    pub default_frame_rate: Option<Tracked<String>>,
    /// `default-script-limits` depth/time pair (unset by default).
    pub default_script_limits: Option<Tracked<Vec<String>>>,
}

impl MovieDefaultsSection {
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            use_network: tracked(true),
            default_size: None,
            default_background_color: None,
            default_frame_rate: None,
            default_script_limits: None,
        }
    }
}

/// SWC inclusion / RSL link settings (top-level elements; Java
/// `Configuration` vars).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwcRslSection {
    /// `externs` symbols.
    pub externs: Tracked<Vec<String>>,
    /// `includes` symbols.
    pub includes: Tracked<Vec<String>>,
    /// `include-inheritance-dependencies-only` (field default false).
    pub include_inheritance_dependencies_only: Tracked<bool>,
    /// `include-resource-bundles` bundle names.
    pub include_resource_bundles: Tracked<Vec<String>>,
    /// `resource-bundle-list` output path (unset by default).
    pub resource_bundle_list: Option<Tracked<String>>,
    /// `runtime-shared-libraries` URLs.
    pub runtime_shared_libraries: Tracked<Vec<String>>,
    /// `runtime-shared-library-path` entries (`swc,url,...`).
    pub runtime_shared_library_path: Tracked<Vec<String>>,
    /// `runtime-shared-library-settings.application-domain` entries
    /// (`swc,domain`).
    pub rsl_application_domain: Tracked<Vec<String>>,
    /// `static-link-runtime-shared-libraries` (field default true).
    pub static_link_runtime_shared_libraries: Tracked<bool>,
    /// `frames.frame` entries (`label,classname...`).
    pub frames_frame: Tracked<Vec<String>>,
}

impl SwcRslSection {
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            externs: empty_list(),
            includes: empty_list(),
            include_inheritance_dependencies_only: tracked(false),
            include_resource_bundles: empty_list(),
            resource_bundle_list: None,
            runtime_shared_libraries: empty_list(),
            runtime_shared_library_path: empty_list(),
            rsl_application_domain: empty_list(),
            static_link_runtime_shared_libraries: tracked(true),
            frames_frame: empty_list(),
        }
    }
}

/// SWF metadata block (`<metadata>` element; Java
/// `MetadataConfiguration` vars).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataSection {
    /// `metadata.title` (unset by default).
    pub title: Option<Tracked<String>>,
    /// `metadata.creator` (unset by default).
    pub creator: Option<Tracked<String>>,
    /// `metadata.publisher` (unset by default).
    pub publisher: Option<Tracked<String>>,
    /// `metadata.date` (unset by default).
    pub date: Option<Tracked<String>>,
    /// `metadata.description` (unset by default).
    pub description: Option<Tracked<String>>,
    /// `metadata.language` codes.
    pub language: Tracked<Vec<String>>,
    /// `metadata.contributor` names.
    pub contributor: Tracked<Vec<String>>,
    /// `metadata.localized-title` entries (`title,lang`).
    pub localized_title: Tracked<Vec<String>>,
    /// `metadata.localized-description` entries (`text,lang`).
    pub localized_description: Tracked<Vec<String>>,
}

impl MetadataSection {
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            title: None,
            creator: None,
            publisher: None,
            date: None,
            description: None,
            language: empty_list(),
            contributor: empty_list(),
            localized_title: empty_list(),
            localized_description: empty_list(),
        }
    }
}

/// Stage-4 ABC optimizer flags (`optimizer.*`; port opt-in with
/// no Java `flex-config.xml` element — CLI layer only, like the
/// derive group's provenance).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizerSection {
    /// `optimizer.optimize` (default off: explicit opt-in only).
    pub optimize: Tracked<bool>,
    /// `optimizer.passes` pass names.
    pub passes: Tracked<Vec<String>>,
}

impl OptimizerSection {
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            optimize: tracked(false),
            passes: empty_list(),
        }
    }
}
