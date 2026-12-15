//! `MxmlAdapter` construction and driver-flag builders.

use super::MxmlAdapter;

impl Default for MxmlAdapter {
    fn default() -> Self {
        Self {
            source_path: None,
            keep_generated: None,
            debug: false,
            // Effective reference default on (`frameworks/flex-config.xml:117`).
            optimize: true,
            keep_embed_metadata: false,
            strict: true,
            abc: crate::resolve::AbcCache::new(),
            main_source: None,
            show_binding_warnings: true,
            warnings: true,
        }
    }
}

impl MxmlAdapter {
    #[must_use]
    pub fn new() -> Self {
        MxmlAdapter::default()
    }
    /// Adapter that resolves package-form component tags through the
    /// driver's source path (`.as`, `.mxml`, `.fxg` implementations).
    #[must_use]
    pub fn with_source_path(source_path: crate::SourcePath) -> Self {
        MxmlAdapter {
            source_path: Some(source_path),
            keep_generated: None,
            debug: false,
            optimize: true,
            keep_embed_metadata: false,
            strict: true,
            abc: crate::resolve::AbcCache::new(),
            main_source: None,
            show_binding_warnings: true,
            warnings: true,
        }
    }
    /// Set the compile target name for `getIsMain()` gating.
    #[must_use]
    pub fn with_main_source(mut self, source: String) -> Self {
        self.main_source = Some(source);
        self
    }
    #[must_use]
    pub fn with_debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }
    /// Set `-compiler.optimize` for generated-unit emission.
    #[must_use]
    pub fn with_optimize(mut self, optimize: bool) -> Self {
        self.optimize = optimize;
        self
    }
    /// Set `-compiler.strict` for generated-unit emission.
    #[must_use]
    pub fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }
    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }
    /// Set `-compiler.show-binding-warnings` for the data-binding
    /// first-pass warning pass.
    #[must_use]
    pub fn with_show_binding_warnings(mut self, show: bool) -> Self {
        self.show_binding_warnings = show;
        self
    }
    /// Set the `-compiler.warnings` master switch.
    #[must_use]
    pub fn with_warnings(mut self, warnings: bool) -> Self {
        self.warnings = warnings;
        self
    }
    /// Adapter that also writes kept generated sources (main +
    /// interface) under `-keep-generated-actionscript`.
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }
}
