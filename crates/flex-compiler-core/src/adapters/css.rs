//! `CssCompiler` adapter: real `flex-css` parse plus `StyleModule` emit.

use super::asc_lower::finish_generate_with;
use super::embed;
use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use flex_css::CheckLevel;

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
    pub(super) keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    pub(super) keep_embed_metadata: bool,
    /// Namespace manifests for qualified type-selector resolution
    pub(super) manifests: Option<crate::NamespaceManifests>,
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

    /// Set the namespace manifests qualified type selectors resolve
    /// through (`StyleModule.setNameMappings`).
    #[must_use]
    pub fn with_manifests(mut self, manifests: crate::NamespaceManifests) -> Self {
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

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Css
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::CSS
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
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let path = embed::display_path(source);
        // `@charset` encoding check first (aborts before any other parse,
        // with no `Error parsing stylesheet` follow-up).
        if let Some(message) = charset_error(&text, &path) {
            return Err(embed::css_diagnostics_error(
                source,
                &[super::report::pathless_error(&message)],
                1,
            ));
        }
        let check = flex_css::check_stylesheet(&text, false, 0, &file_stem(&source.name));
        let lines: Vec<&str> = text.lines().collect();
        // File-order blocks; the abort path prints warnings too (reference
        // interleaves them with errors), the success path keeps warnings
        // as unit diagnostics.
        let mut ordered: Vec<String> = Vec::new();
        let mut errors = 0usize;
        for diag in &check.diags {
            if diag.level == CheckLevel::Error {
                errors += 1;
            }
            ordered.push(if diag.sac {
                embed::css_error_block(&path, &lines, diag)
            } else {
                embed::generic_block(&path, &lines, diag)
            });
        }
        if check.parse_error {
            errors += 1;
            ordered.push(super::report::stylesheet_parse_error(&path, None));
        }
        if errors > 0 {
            return Err(embed::css_diagnostics_error(source, &ordered, errors));
        }
        unit.diagnostics.extend(ordered);
        let sheet = flex_css::parse_stylesheet(&text);
        let defs = flex_css::r#gen::build_style_defs(&sheet, self.advanced);
        for import in flex_css::r#gen::collect_imports(&defs) {
            unit.add_dependency(import.path);
        }
        let stem = file_stem(&source.name);
        unit.add_definition(format!("{stem}_StyleModule"));
        for warning in &sheet.warnings {
            unit.diagnostics
                .push(format!("{}: {}", warning.line, warning.message));
        }
        super::css_checks::check_qualified_types(&sheet, source, &text, symbols, unit);
        // The generated `StyleModule` extends `ModuleBase` and drives
        // the style manager: record its framework references at
        for dep in ["mx.modules.ModuleBase", "mx.styles.IStyleModule"] {
            unit.add_dependency_kinded(dep.to_string(), "i");
        }
        for dep in [
            "mx.styles.CSSStyleDeclaration",
            "mx.styles.StyleManager",
            "mx.styles.IStyleManager2",
            "mx.core.mx_internal",
            "mx.styles.CSSCondition",
            "mx.styles.CSSSelector",
        ] {
            unit.add_dependency(dep.to_string());
        }
        Ok(())
    }

    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let (program, code) = self.generate_prologue(source, unit)?;
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            crate::abc_emit::EmitOptions {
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
        _symbols: &crate::SymbolTable,
    ) -> Result<crate::adapters::asc_lower::PreparedGenerate, CompileError> {
        self.prepare_generate(source, unit)
    }

    fn generate_emit_one(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, prepared)
    }

    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, &prepared)
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        crate::api::rayon_batch(items, jobs, |item| {
            self.generate_prepare_one(item.0, item.1, symbols)
        })
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_zip_mut(items, prepared, jobs, |item, prepared| {
            match prepared.as_ref() {
                Some(prepared) => self.generate_emit_one(item.0, item.1, prepared, symbols),
                None => Err(fail(
                    item.0,
                    Stage::Generate,
                    "missing prepared generate".to_string(),
                )),
            }
        })
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| self.postprocess(item.0, item.1))
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.bytes.is_none() {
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
fn charset_error(text: &str, path: &str) -> Option<String> {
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
