//! `CssCompiler` adapter: real `flex-css` parse plus `StyleModule` emit.

use super::asc_lower::finish_generate_with;
use super::embed;
use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use flex_css::{CheckLevel, CssDiag};

/// `CssCompiler.preprocess` standard externs: classes the generated
/// `StyleModule`/`FlexModuleFactory` source references only because they
/// live in the loading SWF (the reference comment: "The generated source
/// depends on the rest of these defs, but they should already be included
/// in the loading SWF, so we explicitly extern them"). Applied when
/// `!configuration.archiveClassesAndAssets()` — the `mxmlc` CSS-module
/// path, not a `compc` SWC archive. ModuleBase and the FlexModuleFactory
/// family are deliberately absent (frame-1/generated-source use).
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
/// `parse1` runs the real `flex-css` parser and records `ClassReference`
/// imports as dependencies. Reference-fidelity CSS diagnostics (Batik SAC
/// errors, unknown at-rules, bad values, `@font-face` source failures)
/// abort the compile here with pre-rendered blocks; warnings ride
/// `unit.diagnostics` to stderr. `generate` runs the real hand-rolled
/// `StyleModule.vm` emitter.
#[derive(Debug, Default)]
pub struct CssAdapter {
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    keep_generated: Option<crate::generated::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
}

impl CssAdapter {
    #[must_use]
    pub fn new() -> Self {
        CssAdapter::default()
    }

    /// Adapter that also writes the kept style-module source under
    /// `-keep-generated-actionscript` (`CssCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::generated::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }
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
        let defs = flex_css::r#gen::build_style_defs(&sheet, true);
        for import in flex_css::r#gen::collect_imports(&defs) {
            unit.add_dependency(import.path);
        }
        let stem = file_stem(&source.name);
        unit.add_definition(format!("{stem}_StyleModule"));
        for warning in &sheet.warnings {
            unit.diagnostics
                .push(format!("{}: {}", warning.line, warning.message));
        }
        check_qualified_types(&sheet, source, &text, symbols, unit);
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
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let sheet = flex_css::parse_stylesheet(&text);
        let opts = flex_css::r#gen::CodegenOptions {
            module_name: format!("{}_StyleModule", file_stem(&source.name)),
            ..flex_css::r#gen::CodegenOptions::default()
        };
        let output = flex_css::r#gen::emit_style_module(&sheet, &opts);
        if let Some(config) = &self.keep_generated {
            // `CssCompiler`: `<styleModuleName>-generated.as` flat in
            // the generated directory.
            let name = format!("{}-generated.as", file_stem(&source.name));
            let _ = crate::generated::maybe_keep_generated(config, &name, false, &output.code);
        }
        // The generated `StyleModule` extends `ModuleBase` and drives the
        // style manager: record its framework references so the closure
        // walk links the factory movie (cursor block, shader binaries)
        // exactly like the reference's style-module link. Player-namespace
        // imports need no edge (extern); `mx_internal` is a namespace, but
        // the reference records the edge (it resolves through the SWC
        // catalog's `mx.core:mx_internal` def), so it is added here.
        for dep in [
            "mx.modules.ModuleBase",
            "mx.styles.IStyleModule",
            "mx.styles.CSSStyleDeclaration",
            "mx.styles.StyleManager",
            "mx.styles.IStyleManager2",
            "mx.core.mx_internal",
        ] {
            unit.add_dependency(dep.to_string());
        }
        if opts.advanced {
            unit.add_dependency("mx.styles.CSSCondition".to_string());
            unit.add_dependency("mx.styles.CSSSelector".to_string());
        }
        // `@font-face` url embeds feed the loader `fonts:` entry
        // (system-font `local()` sources embed nothing).
        let fonts: Vec<String> = flex_css::r#gen::font_face_embeds(&sheet)
            .iter()
            .filter(|embed| embed.attrs.iter().any(|(k, _)| k == "source"))
            .filter_map(|embed| {
                let family = &embed.attrs.iter().find(|(k, _)| k == "fontFamily")?.1;
                let rest = embed.prop_name.strip_prefix("_embed__font_")?;
                let (rest, style) = rest.rsplit_once('_')?;
                let (_, weight) = rest.rsplit_once('_')?;
                Some(format!(
                    "{family}\t{}\t{}",
                    weight == "bold",
                    style == "italic"
                ))
            })
            .collect();
        if !fonts.is_empty() {
            unit.context.set("mxml.fonts", fonts.join(";"));
        }
        // Same ASC → ABC path as the other adapters: parse the emitted
        // `StyleModule` AS3 and emit real ABC.
        let program = asc_frontend::parser::parse(&output.code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated_text = Some(output.code.clone());
        finish_generate_with(
            source,
            unit,
            &program,
            &output.code,
            crate::abc_emit::EmitOptions {
                keep_embed_metadata: self.keep_embed_metadata,
                ..Default::default()
            },
        )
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

/// Warn for namespace-qualified type selectors the framework does not
/// define (`StyleModule.convertTypeSelector`): `Cannot resolve namespace
/// qualified type`. The check is name-based over the seeded symbol table
/// (an approximation of the manifest lookup, documented in the css-media
/// parity notes).
fn check_qualified_types(
    sheet: &flex_css::StyleSheet,
    source: &Source,
    text: &str,
    symbols: &crate::SymbolTable,
    unit: &mut CompilationUnit,
) {
    let path = embed::display_path(source);
    let default_ns = sheet.namespaces.iter().find(|n| n.prefix.is_none());
    let mut rules: Vec<&flex_css::StyleRule> = Vec::new();
    for rule in &sheet.rules {
        match rule {
            flex_css::Rule::Style(style) => rules.push(style),
            flex_css::Rule::Media(media) => rules.extend(media.rules.iter()),
            flex_css::Rule::FontFace(_)
            | flex_css::Rule::Import(_)
            | flex_css::Rule::IgnoredAtRule { .. } => {}
        }
    }
    for rule in rules {
        for selector in &rule.selectors {
            for part in &selector.ast.parts {
                let Some(name) = part.type_name.as_deref() else {
                    continue;
                };
                if name == "global" || name == "*" {
                    continue;
                }
                let qualified = part.ns_prefix.is_some() || default_ns.is_some();
                if !qualified {
                    continue;
                }
                if !class_defined(symbols, name) {
                    let raw = selector.raw.trim();
                    let display = raw
                        .split('|')
                        .next_back()
                        .unwrap_or(raw)
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let diag = CssDiag {
                        line: i32::try_from(rule.line).unwrap_or(i32::MAX),
                        level: CheckLevel::Warning,
                        sac: false,
                        message: format!(
                            "Cannot resolve namespace qualified type '{name}' in CSS selector '{display}'"
                        ),
                    };
                    let lines: Vec<&str> = text.lines().collect();
                    unit.diagnostics
                        .push(embed::generic_block(&path, &lines, &diag));
                }
            }
        }
    }
}

/// Whether any defined class has this simple name.
fn class_defined(symbols: &crate::SymbolTable, name: &str) -> bool {
    symbols.definitions.keys().any(|def| {
        def.rsplit(['.', ':'])
            .next()
            .is_some_and(|last| last == name)
    })
}
