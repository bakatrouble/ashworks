//! `FXGCompiler` adapter: real `flex-media` validation plus skeleton emit.
//!
//! Java map: `flex2.compiler.fxg.FXGCompiler` (parse1 validates the FXG DOM
//! and declares the component QName; generate emits the skeleton class
//! delegating to `As3Compiler`, the sprite itself lowering at link time
//! through `FlexFXG2SWFTranscoder`). Here validation is
//! [`flex_media::validate_fxg`] (Java positions and messages), failures
//! abort with pre-rendered `FXG parse exception` blocks, drift warnings
//! ride `unit.diagnostics`, and `generate` emits the skeleton AS3 through
//! the shared ASC → ABC path.

use std::fmt::Write as _;

use super::asc_lower::finish_generate_with;
use super::embed;
use super::{fail, sanitize_ident};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `FXGCompiler` codegen path (slot [`CompilerSlot::Fxg`]).
#[derive(Debug, Default)]
pub struct FxgAdapter {
    source_path: Option<crate::SourcePath>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
    /// `-compiler.keep-generated-actionscript` config (skeleton and
    /// `-interface.as` write sites); `None` writes nothing.
    keep_generated: Option<crate::codegen::PreLinkConfig>,
}

impl FxgAdapter {
    #[must_use]
    pub fn new() -> Self {
        FxgAdapter::default()
    }

    /// Adapter that names each view relative to the source-path directory
    /// holding it (`/abs/app/fxg/views/x0.fxg` under `/abs/app` →
    /// `fxg.views.x0`), so absolute paths resolve like relative ones.
    #[must_use]
    pub fn with_source_path(source_path: crate::SourcePath) -> Self {
        FxgAdapter {
            source_path: Some(source_path),
            keep_embed_metadata: false,
            keep_generated: None,
        }
    }

    /// Set the keep-generated config (skeleton/interface write sites).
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
}

impl FxgAdapter {
    /// `(package, class)` of a view: from the source-path-relative name when
    /// the adapter has a source path, else from the source name as given.
    fn class_for(&self, source: &Source) -> (String, String) {
        let relative = self
            .source_path
            .as_ref()
            .and_then(|sp| relative_to_source_path(&source.name, sp));
        derive_fxg_class(relative.as_deref().unwrap_or(&source.name))
    }
}

/// Source name relative to the first source-path directory that contains
/// it (both sides canonicalized when possible); `None` when no directory
/// contains the file.
fn relative_to_source_path(source_name: &str, source_path: &crate::SourcePath) -> Option<String> {
    use std::path::Path;
    let file = std::fs::canonicalize(source_name).unwrap_or_else(|_| Path::new(source_name).into());
    for dir in &source_path.directories {
        let root = std::fs::canonicalize(dir).unwrap_or_else(|_| Path::new(dir).into());
        if let Ok(rest) = file.strip_prefix(&root) {
            return Some(rest.to_string_lossy().replace('\\', "/"));
        }
    }
    None
}

/// Skeleton superclass (`StandardDefs.CLASS_SPARK_SPRITEVISUALELEMENT`).
const SPRITE_VISUAL_ELEMENT: &str = "spark.core.SpriteVisualElement";

/// Derive `(package, ClassName)` from an FXG source path (`fxg/views/x0.fxg`
/// → `fxg.views` + `x0`), mirroring `DocumentInfo` (package from relative
/// path, class from short name) like the MXML adapter. Staged sources carry
/// a `./` prefix (source-path join); absolute paths degrade the same way
/// the MXML adapter does (out of scope: source-path relativization).
fn derive_fxg_class(source_name: &str) -> (String, String) {
    let normalized = source_name.replace('\\', "/");
    let trimmed = normalized.strip_prefix("./").unwrap_or(&normalized);
    let trimmed = trimmed.strip_suffix(".fxg").unwrap_or(trimmed);
    let mut parts: Vec<&str> = trimmed.split('/').collect();
    let file = parts.pop().unwrap_or(trimmed);
    let class = sanitize_ident(file);
    let package = parts
        .into_iter()
        .map(sanitize_ident)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    (package, class)
}

/// Images the document names through `@Embed('…')` (bitmap fill sources),
/// read beside the FXG file. Unreadable files are left out: the transcoder
/// gates the leaf that needs them.
fn bitmap_images(text: &str, source: &Source) -> Vec<crate::UnitImage> {
    let Some(dir) = source
        .file_path
        .as_deref()
        .and_then(std::path::Path::parent)
    else {
        return Vec::new();
    };
    let mut images: Vec<crate::UnitImage> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("@Embed(") {
        let tail = &rest[at + "@Embed(".len()..];
        let inner = &tail[..tail.find(')').unwrap_or(tail.len())];
        let inner = inner.rsplit_once('=').map_or(inner, |(_, value)| value);
        let key = inner.trim().trim_matches(['\'', '"']).to_string();
        rest = tail;
        if key.is_empty() || images.iter().any(|image| image.source == key) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(dir.join(&key)) {
            images.push(crate::UnitImage { source: key, bytes });
        }
    }
    images
}

impl SubCompiler for FxgAdapter {
    fn name(&self) -> &'static str {
        "fxg"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Fxg
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::FXG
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
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let path = embed::display_path(source);
        let lines: Vec<&str> = text.lines().collect();
        match flex_media::validate_fxg(text.as_bytes()) {
            Ok(validation) => {
                for warning in &validation.warnings {
                    unit.diagnostics.push(super::report::warn_col(
                        &path,
                        warning.line,
                        warning.col,
                        &warning.message,
                        &excerpt_for(&lines, warning.line),
                    ));
                }
            }
            Err(error) => {
                let block = super::report::embed_block(
                    &path,
                    error.line,
                    Some(error.col),
                    &format!("FXG parse exception: {}", error.message),
                    &excerpt_for(&lines, error.line),
                );
                return Err(CompileError::ReportedDiagnostics {
                    source: source.name.clone(),
                    body: super::report::join_blocks(std::slice::from_ref(&block)),
                    errors: 1,
                });
            }
        }
        let (package, class) = self.class_for(source);
        let qname = if package.is_empty() {
            class.clone()
        } else {
            format!("{package}.{class}")
        };
        // `FXGCompiler`: the transcoded sprite is an asset of the component
        // class (`unit.getAssets().add(qname, …)`); the linker transcodes the
        // raw FXG bytes into the DefineShape + DefineSprite pair.
        unit.assets.push(crate::UnitAsset {
            class_name: qname.clone(),
            mime: crate::mime::FXG.to_string(),
            bytes: text.as_bytes().to_vec(),
            images: bitmap_images(&text, source),
        });
        unit.add_definition(qname);
        unit.add_dependency(SPRITE_VISUAL_ELEMENT.to_string());
        unit.context.set("fxg.class", class);
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| {
                unit.context.set("fxg.parse2", "ok");
            })
            .map_err(|message| fail(source, Stage::Parse2, message))
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Skeleton analysis runs over the generated AS3 (same delegation
        // as `MxmlCompiler` post-codegen).
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let (package, class) = self.class_for(source);
        let package_decl = if package.is_empty() {
            String::new()
        } else {
            format!("package {package} {{\n")
        };
        let package_close = if package.is_empty() { "" } else { "}" };
        // The reference skeleton assigns the Graphic viewport
        // (`GraphicClassGenerator`: `viewWidth = 100.0;` in the ctor).
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let mut dims = String::new();
        if let Some(width) = graphic_dim(&text, "viewWidth") {
            let _ = writeln!(dims, "        viewWidth = {width};");
        }
        if let Some(height) = graphic_dim(&text, "viewHeight") {
            let _ = writeln!(dims, "        viewHeight = {height};");
        }
        let code = format!(
            "{package_decl}import {SPRITE_VISUAL_ELEMENT};\npublic class {class} extends SpriteVisualElement {{\n    public function {class}() {{\n        super();\n{dims}    }}\n}}\n{package_close}\n"
        );
        let program = asc_frontend::parser::parse(&code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated_text = Some(code.clone());
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            crate::abc_emit::EmitOptions {
                keep_embed_metadata: self.keep_embed_metadata,
                ..Default::default()
            },
        )?;
        // Text wrappers (`FlexFXG2SWFTranscoder` AS generation, ported
        // in flex-media): compile each generated wrapper class as an
        // additional unit beside the skeleton, and keep the skeleton +
        // `-interface.as` stubs next to it like the reference sites.
        let wrappers = flex_media::fxg_text_wrappers(text.as_bytes(), &package, &class);
        for wrapper in &wrappers {
            unit.add_dependency(wrapper.qualified_name.clone());
            unit.embed_classes
                .push((wrapper.qualified_name.clone(), wrapper.source.clone()));
        }
        // A generated RichText/TextGraphic wrapper imports Spark RichText and
        // the Text Layout Framework. `spark.utils.TextUtil`, which those
        // classes use, carries `[ResourceBundle("textLayout")]`
        // (frameworks/projects/spark/src/spark/utils/TextUtil.as:44). Java
        // unions every compilation unit's `resourceBundleHistory` into the
        // loader's `compiledResourceBundleNames`
        // (modules/compiler/src/java/flex2/tools/PreLink.java:848-857); that
        // history is filled from `[ResourceBundle]` metadata as each unit
        // compiles (modules/compiler/src/java/flex2/compiler/as3/SyntaxTreeEvaluator.java:365-378).
        // The wrapper is staged as an embed-class of this unit and only
        // compiles in a later batch, so record its bundle on the owning
        // unit now: the first batch is the snapshot the generated loader
        // bakes into `info()`.
        if !wrappers.is_empty() {
            unit.add_resource_bundle("textLayout".to_string());
        }
        if let Some(config) = &self.keep_generated {
            let main = crate::codegen::generated_name(&package, &class, "-generated.as");
            let _ = crate::codegen::maybe_keep_generated(config, &main, false, &code);
            for wrapper in &wrappers {
                let path = format!("{}.as", wrapper.qualified_name.replace('.', "/"));
                let _ = crate::codegen::maybe_keep_generated(config, &path, false, &wrapper.source);
            }
            if !wrappers.is_empty() {
                let name = crate::codegen::generated_name(&package, &class, "-interface.as");
                let interface = interface_source(&package, &class);
                let _ = crate::codegen::maybe_keep_generated(config, &name, false, &interface);
            }
        }
        Ok(())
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

/// The `-interface.as` stub for a text-bearing view: the reference
/// `InterfaceDef` skeleton with the fixed ATE `_temp*` carrier vars.
fn interface_source(package: &str, class: &str) -> String {
    let package_decl = if package.is_empty() {
        "package \n{\n\n".to_string()
    } else {
        format!("package {package}\n{{\n\n")
    };
    format!(
        "{package_decl}import flashx.textLayout.elements.*;\nimport flashx.textLayout.formats.TextLayoutFormat;\nimport spark.components.RichText;\nimport spark.core.SpriteVisualElement;\n\npublic class {class} extends SpriteVisualElement\n{{\n    public function {class}()\n    {{\n        super();\n    }}\n\n    private static var _temp0:ParagraphElement;\n    private static var _temp1:SpanElement;\n    private static var _temp2:RichText;\n    private static var _temp3:DivElement;\n    private static var _temp4:InlineGraphicElement;\n    private static var _temp5:LinkElement;\n    private static var _temp6:TabElement;\n    private static var _temp7:TCYElement;\n    private static var _temp8:TextLayoutFormat;\n}}\n}}\n"
    )
}

/// First `name="value"` attribute in the document (the `Graphic` root
/// opens first), formatted Java-`double` style (`100` → `100.0`).
fn graphic_dim(text: &str, name: &str) -> Option<String> {
    let at = text.find(name)?;
    let rest = text[at + name.len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = &rest[1..];
    let end = value.find(quote)?;
    let parsed: f64 = value[..end].parse().ok()?;
    let rendered = parsed.to_string();
    if rendered.contains(['.', 'e', 'E']) || !parsed.is_finite() {
        Some(rendered)
    } else {
        Some(format!("{rendered}.0"))
    }
}

/// Excerpt line for a block (`FileUtil.readLine` semantics).
fn excerpt_for(lines: &[&str], line: u32) -> String {
    if line < 1 {
        return lines.first().copied().unwrap_or("").to_string();
    }
    lines
        .get(line as usize - 1)
        .copied()
        .unwrap_or("")
        .to_string()
}
