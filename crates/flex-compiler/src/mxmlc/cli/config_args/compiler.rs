//! Compiler-options group (defined once via `#[derive(FlexConfig)]`
//! in `mxmlc-cli`, its consumer). Each Java variable is ONE field
//! whose `compat` is the canonical dotted spelling and whose `gnu`
//! (plus `aliases` where a third spelling exists) carries the
//! prefix-less Java leaf alias (`CommandLineConfigurator.java:
//! 339-357` auto-generates it; `ConfigurationBuffer.java:304-307`
//! rejects a second set of a single-set variable). `*_value`
//! accessors read the single field. See `docs/workflow/
//! config-crate.md` (FLEX-161).

use flex_config_derive::FlexConfig;

/// Compiler toggles and lists (Java `CompilerConfiguration` subset).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Compiler {
    /// Generate debuggable SWFs (Java `-compiler.debug`, alias
    /// `-debug`; single-set, `CompilerConfiguration.java:693`).
    #[flex(
        compat = "compiler.debug",
        gnu = "debug",
        toml = "debug",
        value_name = "bool"
    )]
    pub debug: Option<bool>,

    /// Enable post-link SWF optimization (Java `-compiler.optimize`,
    /// alias `-optimize`; single-set).
    #[flex(
        compat = "compiler.optimize",
        gnu = "optimize",
        toml = "optimize",
        value_name = "bool"
    )]
    pub optimize: Option<bool>,

    /// AS3 strict error checking (Java `-compiler.strict`, alias
    /// `-strict`; single-set).
    #[flex(
        compat = "compiler.strict",
        gnu = "strict",
        toml = "strict",
        value_name = "bool"
    )]
    pub strict: Option<bool>,

    /// Allow overlapping source-path entries (Java
    /// `-compiler.allow-source-path-overlap`; single-set).
    #[flex(compat = "compiler.allow-source-path-overlap", value_name = "bool")]
    pub allow_source_path_overlap: Option<bool>,

    /// Accessible SWFs (Java `-compiler.accessible`, alias
    /// `-accessible`; single-set).
    #[flex(
        compat = "compiler.accessible",
        gnu = "accessible",
        toml = "accessible",
        value_name = "bool"
    )]
    pub accessible: Option<bool>,

    /// Advanced telemetry (Java `-compiler.advanced-telemetry`).
    #[flex(compat = "compiler.advanced-telemetry", value_name = "bool")]
    pub compiler_advanced_telemetry: Option<bool>,

    /// Compress (Java `-compiler.compress`).
    #[flex(compat = "compiler.compress", value_name = "bool")]
    pub compiler_compress: Option<bool>,

    /// Runtime design layers (Java `-compiler.enable-runtime-design-layers`).
    #[flex(compat = "compiler.enable-runtime-design-layers", value_name = "bool")]
    pub compiler_enable_runtime_design_layers: Option<bool>,

    /// Isolate styles (Java `-compiler.isolate-styles`).
    #[flex(compat = "compiler.isolate-styles", value_name = "bool")]
    pub compiler_isolate_styles: Option<bool>,

    /// Keep all type selectors (Java `-compiler.keep-all-type-selectors`).
    #[flex(compat = "compiler.keep-all-type-selectors", value_name = "bool")]
    pub compiler_keep_all_type_selectors: Option<bool>,

    /// Report invalid styles as warnings.
    #[flex(
        compat = "compiler.report-invalid-styles-as-warnings",
        value_name = "bool"
    )]
    pub compiler_report_invalid_styles_as_warnings: Option<bool>,

    /// Show invalid CSS property warnings.
    #[flex(
        compat = "compiler.show-invalid-css-property-warnings",
        value_name = "bool"
    )]
    pub compiler_show_invalid_css_property_warnings: Option<bool>,

    /// Generate frame loader (Java `-generate-frame-loader`).
    #[flex(compat = "generate-frame-loader", value_name = "bool")]
    pub generate_frame_loader: Option<bool>,

    /// Flash-type fonts (Java `-compiler.fonts.flash-type`).
    #[flex(compat = "compiler.fonts.flash-type", value_name = "bool")]
    pub compiler_fonts_flash_type: Option<bool>,

    /// Qualified type selectors (Java `-compiler.mxml.qualified-type-selectors`).
    #[flex(compat = "compiler.mxml.qualified-type-selectors", value_name = "bool")]
    pub compiler_mxml_qualified_type_selectors: Option<bool>,

    /// Keep generated signatures (Java `-compiler.keep-generated-signatures`).
    #[flex(compat = "compiler.keep-generated-signatures", value_name = "bool")]
    pub compiler_keep_generated_signatures: Option<bool>,

    /// AS3 object model (Java `-compiler.as3`, alias `-as3`;
    /// single-set).
    #[flex(
        compat = "compiler.as3",
        gnu = "as3",
        toml = "as3",
        value_name = "bool"
    )]
    pub as3: Option<bool>,

    /// ES object model (Java `-compiler.es`, alias `-es`;
    /// single-set).
    #[flex(compat = "compiler.es", gnu = "es", toml = "es", value_name = "bool")]
    pub es: Option<bool>,

    /// Warnings toggle (Java `-warnings`).
    #[flex(compat = "warnings", value_name = "bool")]
    pub warnings: Option<bool>,

    /// MXML compatibility version (Java `-compiler.mxml.compatibility-version`).
    #[flex(compat = "compiler.mxml.compatibility-version", value_name = "version")]
    pub compiler_mxml_compatibility_version: Option<String>,

    /// Mobile SWF flag (Java `-compiler.mobile`, default false).
    #[flex(compat = "compiler.mobile", value_name = "bool")]
    pub compiler_mobile: Option<bool>,

    /// Incremental (Java `-compiler.incremental`).
    #[flex(compat = "compiler.incremental", value_name = "bool")]
    pub compiler_incremental: Option<bool>,

    /// Persistent per-unit cache directory (port-only
    /// `--incremental-cache-dir`; see `docs/workflow/incremental.md`).
    /// Absent disables the per-unit cache entirely (the separate
    /// SWC catalog cache stays default-on; see
    /// `FLEX_CATALOG_CACHE` in `book/src/configuration.md` — when
    /// this flag is given, catalogs live in `<dir>/catalogs`).
    #[flex(compat = "incremental-cache-dir", value_name = "dir")]
    pub incremental_cache_dir: Option<String>,

    /// Parallel worker count (port-only `-jobs[=<n>]`, `-j[=<n>]`;
    /// see `docs/workflow/parallelize.md`). Absent = 1 (serial
    /// baseline); bare flag = available parallelism (the `auto`
    /// sentinel). A compiler-driver knob like
    /// `incremental_cache_dir`, hence this group, not `Invocation`.
    #[flex(
        compat = "jobs",
        short = 'j',
        value_name = "n",
        num_args = "0..=1",
        default_missing = "auto"
    )]
    pub jobs: Option<String>,

    /// Doc flag (Java `-compiler.doc`).
    #[flex(compat = "compiler.doc", value_name = "bool")]
    pub compiler_doc: Option<bool>,

    /// Resource-bundle super() hack (Java `-compiler.resource-hack`).
    #[flex(compat = "compiler.resource-hack", value_name = "bool")]
    pub compiler_resource_hack: Option<bool>,

    /// Keep generated ActionScript (Java
    /// `-compiler.keep-generated-actionscript`, leaf alias
    /// `-keep-generated-actionscript`, explicit alias `-keep`
    /// (`Configuration.java:210`); single-set).
    #[flex(
        compat = "compiler.keep-generated-actionscript",
        gnu = "keep-generated-actionscript",
        aliases = ["keep"],
        toml = "keep-generated-actionscript",
        value_name = "bool"
    )]
    pub keep_generated_actionscript: Option<bool>,

    /// ASC lint warnings (Java `-compiler.show-actionscript-warnings`,
    /// alias `-show-actionscript-warnings`; single-set).
    #[flex(
        compat = "compiler.show-actionscript-warnings",
        gnu = "show-actionscript-warnings",
        toml = "show-actionscript-warnings",
        value_name = "bool"
    )]
    pub show_actionscript_warnings: Option<bool>,

    /// Binding-extension warnings (Java
    /// `-compiler.show-binding-warnings`, alias
    /// `-show-binding-warnings`; single-set).
    #[flex(
        compat = "compiler.show-binding-warnings",
        gnu = "show-binding-warnings",
        toml = "show-binding-warnings",
        value_name = "bool"
    )]
    pub show_binding_warnings: Option<bool>,

    /// Deprecated-API warnings (Java
    /// `-compiler.show-deprecation-warnings`, alias
    /// `-show-deprecation-warnings`; single-set).
    #[flex(
        compat = "compiler.show-deprecation-warnings",
        gnu = "show-deprecation-warnings",
        toml = "show-deprecation-warnings",
        value_name = "bool"
    )]
    pub show_deprecation_warnings: Option<bool>,

    /// Extra AS3 metadata to keep (Java `-compiler.keep-as3-metadata`,
    /// leaf alias `-keep-as3-metadata`; allow-multiple).
    #[flex(
        compat = "compiler.keep-as3-metadata",
        gnu = "keep-as3-metadata",
        value_name = "name",
        list,
        union
    )]
    pub compiler_keep_as3_metadata: Vec<String>,

    /// Omit trace statements (Java `-compiler.omit-trace-statements`,
    /// alias `-omit-trace-statements`; single-set, default true).
    #[flex(
        compat = "compiler.omit-trace-statements",
        gnu = "omit-trace-statements",
        toml = "omit-trace-statements",
        value_name = "bool"
    )]
    pub omit_trace_statements: Option<bool>,

    /// Define (Java `-compiler.define`, alias `-define`,
    /// `NAMESPACE::name,value`; allow-multiple, argv order).
    #[flex(
        compat = "compiler.define",
        gnu = "define",
        toml = "define",
        value_name = "name,value"
    )]
    pub define: Vec<String>,
}

impl Compiler {
    /// Resolved debug toggle (one field; dual spellings reject at
    /// parse, as in Java).
    #[must_use]
    pub fn debug_value(&self) -> Option<bool> {
        self.debug
    }

    /// Resolved optimize toggle.
    #[must_use]
    pub fn optimize_value(&self) -> Option<bool> {
        self.optimize
    }

    /// Resolved strict toggle.
    #[must_use]
    pub fn strict_value(&self) -> Option<bool> {
        self.strict
    }

    /// Resolved allow-source-path-overlap toggle.
    #[must_use]
    pub fn allow_source_path_overlap_value(&self) -> Option<bool> {
        self.allow_source_path_overlap
    }

    /// Resolved accessible toggle.
    #[must_use]
    pub fn accessible_value(&self) -> Option<bool> {
        self.accessible
    }

    /// Resolved keep-generated toggle (all three spellings, one field).
    #[must_use]
    pub fn keep_generated_value(&self) -> Option<bool> {
        self.keep_generated_actionscript
    }

    /// Resolved show-actionscript-warnings toggle.
    #[must_use]
    pub fn show_actionscript_value(&self) -> Option<bool> {
        self.show_actionscript_warnings
    }

    /// Resolved show-binding-warnings toggle.
    #[must_use]
    pub fn show_binding_value(&self) -> Option<bool> {
        self.show_binding_warnings
    }

    /// Resolved show-deprecation-warnings toggle.
    #[must_use]
    pub fn show_deprecation_value(&self) -> Option<bool> {
        self.show_deprecation_warnings
    }

    /// Resolved omit-trace-statements toggle.
    #[must_use]
    pub fn omit_trace_value(&self) -> Option<bool> {
        self.omit_trace_statements
    }

    /// Kept AS3 metadata via `split_multi` (`None` when never given).
    #[must_use]
    pub fn keep_as3_metadata_values(&self) -> Option<Vec<String>> {
        flex_config::normalize::split_multi(&self.compiler_keep_as3_metadata)
    }

    /// Effective `-jobs` worker count: absent = 1 (serial
    /// baseline), bare/`auto` = available parallelism, explicit =
    /// the parsed value. Invalid values are rejected by
    /// `validate_cli` (`cli/jobs_flag`); the fallback keeps any
    /// unvalidated path on the baseline.
    #[must_use]
    pub fn effective_jobs(&self) -> usize {
        crate::mxmlc::cli::jobs_flag::effective_jobs_value(self.jobs.as_deref())
    }

    /// All `-define` values in argv order (both spellings, one field).
    #[must_use]
    pub fn define_values(&self) -> Vec<String> {
        self.define.clone()
    }
}
