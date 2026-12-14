//! Dotted `compiler.*` and alias flags (`cli-config` area).
//!
//! Java counterparts: `flex2.tools.CommandLineConfiguration` aliases
//! (`o`, `l`, `keep`, `rslp`, ...) and every dotted `-compiler.*`,
//! `-metadata.*`, `-as3`/`-es`/`-warnings`, `-tools-locale`, `-projector`,
//! `-licenses.license` spelling.
//! All fields are additive (`None`/empty = absent), so layering falls
//! through to the config; the covered subset that affects compilation is
//! read by `stage`/`movie`, the rest is accepted-and-ignored.
//!
//! Every boolean flag uses `require_equals`: a bare `-compiler.debug`
//! means `true` without consuming the following file-spec as its value
//! (a file spec, bare `-compiler.debug`, then another file spec reports
//! interspersed defaults, so both file specs stay positionals).

use clap::Parser;

/// Dotted/alias flags (keeps `swc_flags.rs` under the layout line cap).
#[derive(Debug, Default, Parser)]
pub(crate) struct DottedFlags {
    /// Debug SWFs via the dotted spelling (Java `-compiler.debug`).
    #[arg(
        long = "compiler.debug",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_debug: Option<bool>,

    /// Optimize via the dotted spelling (Java `-compiler.optimize`).
    #[arg(
        long = "compiler.optimize",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_optimize: Option<bool>,

    /// Strict via the dotted spelling (Java `-compiler.strict`).
    #[arg(
        long = "compiler.strict",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_strict: Option<bool>,

    /// Accessible via the dotted spelling (Java `-compiler.accessible`).
    #[arg(
        long = "compiler.accessible",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_accessible: Option<bool>,

    /// Advanced telemetry (Java `-compiler.advanced-telemetry`).
    #[arg(
        long = "compiler.advanced-telemetry",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_advanced_telemetry: Option<bool>,

    /// Context root (Java `-compiler.context-root`).
    #[arg(long = "compiler.context-root", value_name = "context-path")]
    pub(crate) compiler_context_root: Option<String>,

    /// Compress (Java `-compiler.compress`).
    #[arg(
        long = "compiler.compress",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_compress: Option<bool>,

    /// Runtime design layers (Java `-compiler.enable-runtime-design-layers`).
    #[arg(
        long = "compiler.enable-runtime-design-layers",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_enable_runtime_design_layers: Option<bool>,

    /// Isolate styles (Java `-compiler.isolate-styles`).
    #[arg(
        long = "compiler.isolate-styles",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_isolate_styles: Option<bool>,

    /// Keep all type selectors (Java `-compiler.keep-all-type-selectors`).
    #[arg(
        long = "compiler.keep-all-type-selectors",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_keep_all_type_selectors: Option<bool>,

    /// Report invalid styles as warnings (Java
    /// `-compiler.report-invalid-styles-as-warnings`).
    #[arg(
        long = "compiler.report-invalid-styles-as-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_report_invalid_styles_as_warnings: Option<bool>,

    /// Show invalid CSS property warnings (Java
    /// `-compiler.show-invalid-css-property-warnings`).
    #[arg(
        long = "compiler.show-invalid-css-property-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_show_invalid_css_property_warnings: Option<bool>,

    /// Generate frame loader (Java `-generate-frame-loader`).
    #[arg(
        long = "generate-frame-loader",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) generate_frame_loader: Option<bool>,

    /// Flash-type fonts (Java `-compiler.fonts.flash-type`).
    #[arg(
        long = "compiler.fonts.flash-type",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_fonts_flash_type: Option<bool>,

    /// Local font paths (Java `-compiler.fonts.local-font-paths`).
    #[arg(long = "compiler.fonts.local-font-paths", value_name = "path")]
    pub(crate) compiler_fonts_local_font_paths: Vec<String>,

    /// Language range (Java `-compiler.fonts.languages.language-range`).
    #[arg(long = "compiler.fonts.languages.language-range", value_name = "range")]
    pub(crate) compiler_fonts_language_range: Option<String>,

    /// AS3 file encoding (Java `-compiler.actionscript-file-encoding`).
    #[arg(long = "compiler.actionscript-file-encoding", value_name = "string")]
    pub(crate) compiler_actionscript_file_encoding: Option<String>,

    /// Minimum supported version (Java `-compiler.minimum-supported-version`).
    #[arg(long = "compiler.minimum-supported-version", value_name = "string")]
    pub(crate) compiler_minimum_supported_version: Option<String>,

    /// MXML minimum supported version (Java
    /// `-compiler.mxml.minimum-supported-version`).
    #[arg(
        long = "compiler.mxml.minimum-supported-version",
        value_name = "string"
    )]
    pub(crate) compiler_mxml_minimum_supported_version: Option<String>,

    /// Qualified type selectors (Java
    /// `-compiler.mxml.qualified-type-selectors`).
    #[arg(
        long = "compiler.mxml.qualified-type-selectors",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_mxml_qualified_type_selectors: Option<bool>,

    /// Keep generated signatures (Java `-compiler.keep-generated-signatures`).
    #[arg(
        long = "compiler.keep-generated-signatures",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_keep_generated_signatures: Option<bool>,

    /// Keep generated ActionScript via the dotted spelling (Java
    /// `-compiler.keep-generated-actionscript`).
    #[arg(
        long = "compiler.keep-generated-actionscript",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_keep_generated_actionscript: Option<bool>,

    /// Signature directory (Java `-compiler.signature-directory`).
    #[arg(long = "compiler.signature-directory", value_name = "dir")]
    pub(crate) compiler_signature_directory: Option<String>,

    /// Incremental (Java `-compiler.incremental`).
    #[arg(
        long = "compiler.incremental",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_incremental: Option<bool>,

    /// Doc flag (Java `-compiler.doc`).
    #[arg(
        long = "compiler.doc",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_doc: Option<bool>,

    /// Preloader (Java `-compiler.preloader`).
    #[arg(long = "compiler.preloader", value_name = "string")]
    pub(crate) compiler_preloader: Option<String>,

    /// Defaults CSS files (Java `-compiler.defaults-css-files`).
    #[arg(long = "compiler.defaults-css-files", value_name = "filename")]
    pub(crate) compiler_defaults_css_files: Vec<String>,

    /// Define (Java `-compiler.define` / `-define`, `NAMESPACE::name,value`).
    #[arg(long = "compiler.define", value_name = "name,value")]
    pub(crate) compiler_define: Vec<String>,

    /// Short `-define` spelling (alias for `compiler.define`).
    #[arg(long = "define", value_name = "name,value")]
    pub(crate) define: Vec<String>,

    /// AS3 object model (Java `-as3`, `-compiler.as3`).
    #[arg(
        long = "as3",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) as3: Option<bool>,

    /// ES object model (Java `-es`, `-compiler.es`).
    #[arg(
        long = "es",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) es: Option<bool>,

    /// Warnings toggle (Java `-warnings`).
    #[arg(
        long = "warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) warnings: Option<bool>,

    /// Tools locale (Java `-tools-locale`).
    #[arg(long = "tools-locale", value_name = "locale")]
    pub(crate) tools_locale: Option<String>,

    /// Resource-bundle super() hack (Java `-compiler.resource-hack`,
    /// hidden `CompilerConfiguration.java:1502-1520`).
    #[arg(
        long = "compiler.resource-hack",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_resource_hack: Option<bool>,

    /// Projector (Java `-projector`).
    #[arg(long = "projector", value_name = "file")]
    pub(crate) projector: Option<String>,

    /// Metadata title (Java `-metadata.title`).
    #[arg(long = "metadata.title", value_name = "text")]
    pub(crate) metadata_title: Option<String>,

    /// Metadata creator (Java `-metadata.creator`).
    #[arg(long = "metadata.creator", value_name = "name")]
    pub(crate) metadata_creator: Option<String>,

    /// Metadata publisher (Java `-metadata.publisher`).
    #[arg(long = "metadata.publisher", value_name = "name")]
    pub(crate) metadata_publisher: Option<String>,

    /// Metadata language (Java `-metadata.language`).
    #[arg(long = "metadata.language", value_name = "code")]
    pub(crate) metadata_language: Vec<String>,

    /// Metadata date (Java `-metadata.date`).
    #[arg(long = "metadata.date", value_name = "text")]
    pub(crate) metadata_date: Option<String>,

    /// Metadata description (Java `-metadata.description`).
    #[arg(long = "metadata.description", value_name = "text")]
    pub(crate) metadata_description: Option<String>,

    /// Metadata contributor (Java `-metadata.contributor`).
    #[arg(long = "metadata.contributor", value_name = "name")]
    pub(crate) metadata_contributor: Vec<String>,

    /// Localized title (Java `-metadata.localized-title`).
    #[arg(long = "metadata.localized-title", value_name = "title,lang")]
    pub(crate) metadata_localized_title: Vec<String>,

    /// Localized description (Java `-metadata.localized-description`).
    #[arg(long = "metadata.localized-description", value_name = "text,lang")]
    pub(crate) metadata_localized_description: Vec<String>,

    /// Raw metadata (Java `-raw-metadata`).
    #[arg(long = "raw-metadata", value_name = "xml")]
    pub(crate) raw_metadata: Option<String>,

    /// Licenses (Java `-licenses.license`).
    #[arg(long = "licenses.license", value_name = "product,serial")]
    pub(crate) licenses_license: Vec<String>,

    /// Library-path short alias (Java `-l`, alias for
    /// `compiler.library-path`).
    #[arg(short = 'l', value_name = "swc-or-dir")]
    pub(crate) l_alias: Vec<String>,

    /// Keep short alias (Java `-keep`, alias for
    /// `compiler.keep-generated-actionscript`).
    #[arg(
        long = "keep",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) keep_alias: Option<bool>,

    /// Compiler locales via the dotted spelling (Java `-compiler.locale`).
    #[arg(long = "compiler.locale", value_name = "locale")]
    pub(crate) compiler_locale: Vec<String>,

    /// Deprecated-API warnings (Java `compiler.show-deprecation-warnings`,
    /// which also accepts the prefix-less `-show-deprecation-warnings`
    /// spelling). Default on; accepted here and ignored, no deprecated API
    /// warning rendering exists yet.
    #[arg(
        long = "compiler.show-deprecation-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) compiler_show_deprecation_warnings: Option<bool>,

    /// Prefix-less alias for the flag above (`-show-deprecation-warnings`).
    #[arg(
        long = "show-deprecation-warnings",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub(crate) show_deprecation_warnings: Option<bool>,

    /// RSL application domain (`-rsl-domain=swc,domain,…`, Java alias for
    /// `runtime-shared-library-settings.application-domain`). Accepted and
    /// recorded; the static-link default makes it a no-op.
    #[arg(long = "rsl-domain", value_name = "swc,domain")]
    pub(crate) rsl_domain: Vec<String>,
}
