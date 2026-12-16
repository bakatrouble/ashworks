//! `I18nAdapter` construction + properties-parse memo (split
//! from `mod.rs` for the layout cap after the FLEX-4 union).

use super::props;

/// `I18nCompiler` codegen path (slot [`CompilerSlot::I18n`]).
#[derive(Debug, Clone)]
pub struct I18nAdapter {
    /// `-locale` values (default `en_US`, like the shipped config).
    pub locales: Vec<String>,
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    pub(super) keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    pub(super) keep_embed_metadata: bool,
    /// `-compiler.resource-hack` (`CompilerConfiguration.java:1502-1520`):
    /// bundle constructors call `super()` with no arguments.
    pub(super) resource_hack: bool,
    /// Compatibility version below 3.0 (`PropertyText.flex2Compatible`,
    pub(super) flex2_compatible: bool,
    /// In-compile properties-parse memo (slice 6), shared across
    /// clones (`Arc`): parse1/analyze1/generate parse identically.
    pub(super) parse_memo: std::sync::Arc<super::super::ParseMemo<props::ParsedProperties>>,
}

impl Default for I18nAdapter {
    fn default() -> Self {
        Self {
            locales: vec!["en_US".to_string()],
            keep_generated: None,
            keep_embed_metadata: false,
            resource_hack: false,
            flex2_compatible: false,
            parse_memo: std::sync::Arc::new(super::super::ParseMemo::new()),
        }
    }
}

impl I18nAdapter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_locales(locales: Vec<String>) -> Self {
        if locales.is_empty() {
            Self::default()
        } else {
            Self {
                locales,
                keep_generated: None,
                keep_embed_metadata: false,
                resource_hack: false,
                flex2_compatible: false,
                parse_memo: std::sync::Arc::new(super::super::ParseMemo::new()),
            }
        }
    }

    /// Adapter that also writes kept bundle sources under
    /// `-keep-generated-actionscript` (`I18nCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }

    /// Set the `-compiler.resource-hack` gate (`I18nCompiler.codegenSuper`,
    /// `I18nCompiler.java:417-432`).
    #[must_use]
    pub fn with_resource_hack(mut self, hack: bool) -> Self {
        self.resource_hack = hack;
        self
    }

    /// Set flex2 compatibility from the mxml compatibility-version
    #[must_use]
    pub fn with_compatibility_version(mut self, version: Option<&str>) -> Self {
        self.flex2_compatible = version.is_some_and(|v| {
            let mut triple = [0u32; 3];
            for (slot, part) in triple.iter_mut().zip(v.split('.')) {
                match part.trim().parse::<u32>() {
                    Ok(value) => *slot = value,
                    Err(_) => return false,
                }
            }
            let packed = (triple[0] << 24) + (triple[1] << 16) + triple[2];
            packed != 0 && packed < 0x0300_0000
        });
        self
    }
}

impl I18nAdapter {
    /// Memoized properties parse (slice 6): parse1/analyze1/
    /// generate parse the identical text under the same
    /// flex2-compatibility flag (keyed here).
    pub(super) fn memoized_parse(&self, text: &str) -> std::sync::Arc<props::ParsedProperties> {
        let key = super::super::memo_text_key(text, &[u8::from(self.flex2_compatible)]);
        if let Some(hit) = self.parse_memo.get(key) {
            return hit;
        }
        let rc = std::sync::Arc::new(props::parse_properties_detailed(
            text,
            self.flex2_compatible,
        ));
        self.parse_memo.insert(key, std::sync::Arc::clone(&rc));
        rc
    }

    /// `(hits, misses)` of the in-compile parse memo (slice 6).
    #[must_use]
    pub fn parse_memo_stats(&self) -> (u64, u64) {
        self.parse_memo.stats()
    }
}
