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
            abc: flex_resolve::resolve::AbcCache::new(),
            main_source: None,
            show_binding_warnings: true,
            warnings: true,
            parse_memo: super::super::ParseMemo::new(),
            defines: Vec::new(),
            compiling_for_air: false,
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
    pub fn with_source_path(source_path: flex_resolve::SourcePath) -> Self {
        MxmlAdapter {
            source_path: Some(source_path),
            keep_generated: None,
            debug: false,
            optimize: true,
            keep_embed_metadata: false,
            strict: true,
            abc: flex_resolve::resolve::AbcCache::new(),
            main_source: None,
            show_binding_warnings: true,
            warnings: true,
            parse_memo: super::super::ParseMemo::new(),
            defines: Vec::new(),
            compiling_for_air: false,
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
    /// Set `-define` values for generated/script-body parses.
    #[must_use]
    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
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
    /// Set compiling-for-AIR (`airglobal.swc` on the external path):
    /// MXML generation seeds the AIR-only implicit imports
    /// (`InterfaceCompiler.java:742,760`).
    #[must_use]
    pub fn with_compiling_for_air(mut self, air: bool) -> Self {
        self.compiling_for_air = air;
        self
    }
    /// Adapter that also writes kept generated sources (main +
    /// interface) under `-keep-generated-actionscript`.
    #[must_use]
    pub fn with_keep_generated(mut self, config: flex_prelink::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }
}

impl MxmlAdapter {
    /// Memoized `parse_all_mxml` (slice 6): parse1/parse2/generate
    /// parse the identical text; generate clones the shared tree
    /// before its model-source substitution mutates it.
    pub(super) fn parse_memoized(
        &self,
        source: &flex_resolve::Source,
        text: &str,
    ) -> Result<std::sync::Arc<flex_mxml::dom::Document>, flex_resolve::CompileError> {
        let key = super::super::memo_text_key(text, &[]);
        if let Some(hit) = self.parse_memo.get(key) {
            return Ok(hit);
        }
        let doc = super::parse::parse_all_mxml(source, text)?;
        let rc = std::sync::Arc::new(doc);
        self.parse_memo.insert(key, std::sync::Arc::clone(&rc));
        Ok(rc)
    }

    /// `(hits, misses)` of the in-compile parse memo (slice 6).
    #[must_use]
    pub fn parse_memo_stats(&self) -> (u64, u64) {
        self.parse_memo.stats()
    }
}
