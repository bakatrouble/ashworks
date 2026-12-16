//! Compiler-options group (defined once via `#[derive(FlexConfig)]`
//! in `mxmlc-cli`, its consumer). Dotted/prefix-less spellings stay
//! separate fields; `*_value` accessors merge them exactly as the
//! former `Args::cli_overrides` did.

use flex_config_derive::FlexConfig;

/// Compiler toggles and lists (Java `CompilerConfiguration` subset).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Compiler {
    /// Generate debuggable SWFs (Java `-compiler.debug`).
    #[flex(compat = "debug", canonical = "compiler.debug", value_name = "bool")]
    pub debug: Option<bool>,

    /// Enable post-link SWF optimization (Java `-compiler.optimize`).
    #[flex(
        compat = "optimize",
        canonical = "compiler.optimize",
        value_name = "bool"
    )]
    pub optimize: Option<bool>,

    /// AS3 strict error checking (Java `-compiler.strict`).
    #[flex(compat = "strict", canonical = "compiler.strict", value_name = "bool")]
    pub strict: Option<bool>,

    /// Accessible SWFs (Java `-compiler.accessible`).
    #[flex(
        compat = "accessible",
        canonical = "compiler.accessible",
        value_name = "bool"
    )]
    pub accessible: Option<bool>,

    /// Debug SWFs via the dotted spelling (Java `-compiler.debug`).
    #[flex(compat = "compiler.debug", value_name = "bool")]
    pub compiler_debug: Option<bool>,

    /// Optimize via the dotted spelling (Java `-compiler.optimize`).
    #[flex(compat = "compiler.optimize", value_name = "bool")]
    pub compiler_optimize: Option<bool>,

    /// Strict via the dotted spelling (Java `-compiler.strict`).
    #[flex(compat = "compiler.strict", value_name = "bool")]
    pub compiler_strict: Option<bool>,

    /// Accessible via the dotted spelling (Java `-compiler.accessible`).
    #[flex(compat = "compiler.accessible", value_name = "bool")]
    pub compiler_accessible: Option<bool>,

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

    /// AS3 object model (Java `-as3`, `-compiler.as3`).
    #[flex(compat = "as3", canonical = "compiler.as3", value_name = "bool")]
    pub as3: Option<bool>,

    /// ES object model (Java `-es`, `-compiler.es`).
    #[flex(compat = "es", canonical = "compiler.es", value_name = "bool")]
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
    /// Absent disables the cache entirely.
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

    /// Keep generated ActionScript (Java `-keep-generated-actionscript`).
    #[flex(
        compat = "keep-generated-actionscript",
        canonical = "compiler.keep-generated-actionscript",
        value_name = "bool"
    )]
    pub keep_generated_actionscript: Option<bool>,

    /// Keep generated ActionScript via the dotted spelling.
    #[flex(compat = "compiler.keep-generated-actionscript", value_name = "bool")]
    pub compiler_keep_generated_actionscript: Option<bool>,

    /// Keep short alias (Java `-keep`).
    #[flex(
        compat = "keep",
        canonical = "compiler.keep-generated-actionscript",
        value_name = "bool"
    )]
    pub keep_alias: Option<bool>,

    /// ASC lint warnings (`-show-actionscript-warnings`).
    #[flex(
        compat = "show-actionscript-warnings",
        canonical = "compiler.show-actionscript-warnings",
        value_name = "bool"
    )]
    pub show_actionscript_warnings: Option<bool>,

    /// Dotted spelling of the flag above.
    #[flex(compat = "compiler.show-actionscript-warnings", value_name = "bool")]
    pub compiler_show_actionscript_warnings: Option<bool>,

    /// Binding-extension warnings (`-show-binding-warnings`).
    #[flex(
        compat = "show-binding-warnings",
        canonical = "compiler.show-binding-warnings",
        value_name = "bool"
    )]
    pub show_binding_warnings: Option<bool>,

    /// Dotted spelling of the flag above.
    #[flex(compat = "compiler.show-binding-warnings", value_name = "bool")]
    pub compiler_show_binding_warnings: Option<bool>,

    /// Deprecated-API warnings (Java `compiler.show-deprecation-warnings`).
    #[flex(compat = "compiler.show-deprecation-warnings", value_name = "bool")]
    pub compiler_show_deprecation_warnings: Option<bool>,

    /// Prefix-less alias for the flag above.
    #[flex(
        compat = "show-deprecation-warnings",
        canonical = "compiler.show-deprecation-warnings",
        value_name = "bool"
    )]
    pub show_deprecation_warnings: Option<bool>,

    /// Extra AS3 metadata to keep (Java `-compiler.keep-as3-metadata+=…`).
    #[flex(
        compat = "compiler.keep-as3-metadata",
        value_name = "name",
        list,
        union
    )]
    pub compiler_keep_as3_metadata: Vec<String>,

    /// Omit trace statements (Java `-compiler.omit-trace-statements`,
    /// `CompilerConfiguration.java:1444-1457`; default true).
    #[flex(compat = "compiler.omit-trace-statements", value_name = "bool")]
    pub compiler_omit_trace_statements: Option<bool>,

    /// Prefix-less alias (Java `-omit-trace-statements`).
    #[flex(
        compat = "omit-trace-statements",
        canonical = "compiler.omit-trace-statements",
        value_name = "bool"
    )]
    pub omit_trace_statements: Option<bool>,

    /// Define (Java `-compiler.define`, `NAMESPACE::name,value`).
    #[flex(compat = "compiler.define", value_name = "name,value")]
    pub compiler_define: Vec<String>,

    /// Short `-define` spelling (alias for `compiler.define`).
    #[flex(
        compat = "define",
        canonical = "compiler.define",
        value_name = "name,value"
    )]
    pub define: Vec<String>,
}

impl Compiler {
    /// Resolved debug toggle (short spelling wins; `cli_overrides`).
    #[must_use]
    pub fn debug_value(&self) -> Option<bool> {
        self.debug.or(self.compiler_debug)
    }

    /// Resolved optimize toggle (short spelling wins).
    #[must_use]
    pub fn optimize_value(&self) -> Option<bool> {
        self.optimize.or(self.compiler_optimize)
    }

    /// Resolved strict toggle (short spelling wins).
    #[must_use]
    pub fn strict_value(&self) -> Option<bool> {
        self.strict.or(self.compiler_strict)
    }

    /// Resolved accessible toggle (short spelling wins).
    #[must_use]
    pub fn accessible_value(&self) -> Option<bool> {
        self.accessible.or(self.compiler_accessible)
    }

    /// Resolved keep-generated toggle (long, then `-keep`, then dotted).
    #[must_use]
    pub fn keep_generated_value(&self) -> Option<bool> {
        self.keep_generated_actionscript
            .or(self.keep_alias)
            .or(self.compiler_keep_generated_actionscript)
    }

    /// Resolved show-actionscript-warnings toggle.
    #[must_use]
    pub fn show_actionscript_value(&self) -> Option<bool> {
        self.show_actionscript_warnings
            .or(self.compiler_show_actionscript_warnings)
    }

    /// Resolved show-binding-warnings toggle.
    #[must_use]
    pub fn show_binding_value(&self) -> Option<bool> {
        self.show_binding_warnings
            .or(self.compiler_show_binding_warnings)
    }

    /// Resolved show-deprecation-warnings toggle (prefix-less wins).
    #[must_use]
    pub fn show_deprecation_value(&self) -> Option<bool> {
        self.show_deprecation_warnings
            .or(self.compiler_show_deprecation_warnings)
    }

    /// Resolved omit-trace-statements toggle (prefix-less wins).
    #[must_use]
    pub fn omit_trace_value(&self) -> Option<bool> {
        self.omit_trace_statements
            .or(self.compiler_omit_trace_statements)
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
        crate::cli::jobs_flag::effective_jobs_value(self.jobs.as_deref())
    }

    /// All `-define` values (short spelling first, as the driver's
    /// arity check chains them).
    #[must_use]
    pub fn define_values(&self) -> Vec<String> {
        let mut out = self.define.clone();
        out.extend(self.compiler_define.iter().cloned());
        out
    }
}
