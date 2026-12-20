//! `CssCompiler` adapter: real `flex-css` parse plus `StyleModule` emit.

use super::{fail, file_stem};
use crate::asc_lower::finish_generate_with;
use flex_resolve::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `CssCompiler.preprocess` standard externs: classes the generated
/// `StyleModule`/`FlexModuleFactory` source references only because they
pub const STANDARD_EXTERNS: [&str; 23] = [
    "mx.styles:CSSStyleDeclaration",
    "mx.preloaders:DownloadProgressBar",
    "mx.events:FlexEvent",
    "mx.core:FlexSprite",
    "mx.messaging.config:LoaderConfig",
    "mx.modules:ModuleEvent",
    "mx.modules:ModuleManager",
    "mx.preloaders:Preloader",
    "mx.events:StyleEvent",
    "mx.managers:SystemChildrenList",
    "mx.managers:SystemManager",
    "mx.managers:SystemRawChildrenList",
    "mx.core:IChildList",
    "mx.core:IFlexDisplayObject",
    "mx.managers:IFocusManagerContainer",
    "mx.core:IInvalidating",
    "mx.managers:ILayoutManagerClient",
    "mx.modules:IModuleInfo",
    "mx.core:IRawChildrenContainer",
    "mx.styles:ISimpleStyleClient",
    "mx.styles:IStyleClient",
    "mx.managers:ISystemManager",
    "mx.core:IUIComponent",
];

/// `CssCompiler` codegen path (slot [`CompilerSlot::Css`]).
///
#[derive(Debug)]
pub struct CssAdapter {
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    pub(super) keep_generated: Option<flex_prelink::codegen::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    pub(super) keep_embed_metadata: bool,
    /// Namespace manifests for qualified type-selector resolution
    pub(super) manifests: Option<flex_resolve::NamespaceManifests>,
    /// `StyleModule.advanced` (`CssCompiler.parse1`,
    /// `CssCompiler.java:287-295`): off at or below compatibility 3.0.
    pub(super) advanced: bool,
}

impl Default for CssAdapter {
    fn default() -> Self {
        CssAdapter {
            keep_generated: None,
            keep_embed_metadata: false,
            manifests: None,
            advanced: true,
        }
    }
}

impl CssAdapter {
    #[must_use]
    pub fn new() -> Self {
        CssAdapter::default()
    }

    /// Adapter that also writes the kept style-module source under
    /// `-keep-generated-actionscript` (`CssCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: flex_prelink::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }

    /// Set the namespace manifests qualified type selectors resolve
    /// through (`StyleModule.setNameMappings`).
    #[must_use]
    pub fn with_manifests(mut self, manifests: flex_resolve::NamespaceManifests) -> Self {
        self.manifests = Some(manifests);
        self
    }

    /// Set the advanced/legacy gate from the effective
    /// `-compiler.mxml.compatibility-version` string: `CssCompiler.parse1`
    #[must_use]
    pub fn with_compatibility_version(mut self, version: Option<&str>) -> Self {
        self.advanced = advanced_for_compatibility(version);
        self
    }
}

/// Packed-version compare against `VERSION_3_0` (`0x03000000`):
fn advanced_for_compatibility(version: Option<&str>) -> bool {
    let Some(version) = version else {
        return true;
    };
    let mut triple = [0u32; 3];
    for (slot, part) in triple.iter_mut().zip(version.split('.')) {
        match part.trim().parse() {
            Ok(value) => *slot = value,
            Err(_) => return true,
        }
    }
    triple > [3, 0, 0]
}

impl SubCompiler for CssAdapter {
    fn name(&self) -> &'static str {
        "css"
    }

    // `parse1` reads symbols (qualified-type checks) but writes
    // only the unit; the entry symbols are in the parse key.
    fn parse_caching_eligible(&self) -> bool {
        true
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Css
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == flex_resolve::mime::CSS
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| ())
            .map_err(|message| fail(source, Stage::Preprocess, message))
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut flex_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        // Slice 12: prepare+tail composition (see css_parse1.rs).
        let sheet = self.parse1_prepare_with(source, unit)?;
        self.parse1_tail_with(source, unit, symbols, &sheet)
    }

    // Slice 12 rung (a): CSS parse1 splits catalog-free
    // prepare (payload = parsed sheet) from the qualified-
    // type catalog tail; grouped batch2 Parse1 admits CSS.
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }

    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &flex_resolve::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<flex_resolve::api::Parse1Prepared>> {
        Some(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            self.parse1_prepare_with(item.0, item.1)
                .map(|sheet| Some(Box::new(sheet) as Box<dyn std::any::Any + Send>))
        }))
    }

    fn parse1_tail(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut flex_resolve::SymbolTable,
        payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CompileError> {
        let Some(payload) = payload else {
            return Err(fail(
                source,
                Stage::Parse1,
                "missing prepared sheet".to_string(),
            ));
        };
        let sheet = payload
            .downcast::<flex_css::StyleSheet>()
            .map_err(|_| fail(source, Stage::Parse1, "invalid prepared sheet".to_string()))?;
        self.parse1_tail_with(source, unit, symbols, &sheet)
    }

    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut flex_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut flex_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        let (program, code) = self.generate_prologue(source, unit)?;
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            flex_resolve::abc_emit::EmitOptions {
                keep_embed_metadata: self.keep_embed_metadata,
                emit_source_name: Some(format!("{}-generated.as", file_stem(&source.name))),
                ..Default::default()
            },
        )
    }

    fn supports_generate_batch(&self) -> bool {
        true
    }

    fn generate_prepare_one(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        _symbols: &flex_resolve::SymbolTable,
    ) -> Result<flex_resolve::prepared::PreparedGenerate, CompileError> {
        self.prepare_generate(source, unit)
    }

    fn generate_emit_one(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &flex_resolve::prepared::PreparedGenerate,
        _symbols: &flex_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, prepared)
    }

    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: flex_resolve::prepared::PreparedGenerate,
        _symbols: &flex_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, &prepared)
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &flex_resolve::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<flex_resolve::prepared::PreparedGenerate, CompileError>>> {
        Some(flex_resolve::pool::rayon_batch(items, jobs, |item| {
            self.generate_prepare_one(item.0, item.1, symbols)
        }))
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<flex_resolve::prepared::PreparedGenerate>],
        symbols: &flex_resolve::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(flex_resolve::pool::rayon_batch_zip_mut(
            items,
            prepared,
            jobs,
            |item, prepared| match prepared.as_ref() {
                Some(prepared) => self.generate_emit_one(item.0, item.1, prepared, symbols),
                None => Err(fail(
                    item.0,
                    Stage::Generate,
                    "missing prepared generate".to_string(),
                )),
            },
        ))
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            self.postprocess(item.0, item.1)
        }))
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.generated.bytes().is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}

/// `@charset "name";` must lead the file with a supported encoding
/// (`StyleParser.readCSSCharset`); anything else is a pathless error.
pub(super) fn charset_error(text: &str, path: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut start = 0;
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        start = 3;
    }
    let rest = &text[start.min(text.len())..];
    let after = rest.strip_prefix("@charset \"")?;
    let end = after.find('"')?;
    let name = &after[..end];
    let tail = &after[end + 1..];
    if !tail.starts_with(';') {
        return None;
    }
    if is_supported_charset(name) {
        return None;
    }
    Some(format!(
        "@charset rule contains an invalid or unsupported charset encoding, {name}. Problem found in stylesheet {path}"
    ))
}

/// Java `Charset.isSupported` subset that stylesheets plausibly name.
fn is_supported_charset(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "utf-8"
            | "utf8"
            | "us-ascii"
            | "ascii"
            | "iso-8859-1"
            | "iso-8859-2"
            | "iso-8859-3"
            | "iso-8859-4"
            | "iso-8859-5"
            | "iso-8859-6"
            | "iso-8859-7"
            | "iso-8859-8"
            | "iso-8859-9"
            | "iso-8859-13"
            | "iso-8859-15"
            | "latin1"
            | "utf-16"
            | "utf-16be"
            | "utf-16le"
            | "windows-1250"
            | "windows-1251"
            | "windows-1252"
            | "windows-1253"
            | "windows-1254"
            | "windows-1255"
            | "windows-1256"
            | "windows-1257"
            | "windows-1258"
            | "shift_jis"
            | "euc-jp"
            | "euc-kr"
            | "gb2312"
            | "gbk"
            | "big5"
    )
}
