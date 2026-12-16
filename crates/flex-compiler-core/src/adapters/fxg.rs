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
    pub(super) keep_embed_metadata: bool,
    /// `-compiler.keep-generated-actionscript` config (skeleton and
    /// `-interface.as` write sites); `None` writes nothing.
    pub(super) keep_generated: Option<crate::codegen::PreLinkConfig>,
}

impl FxgAdapter {
    #[must_use]
    pub fn new() -> Self {
        FxgAdapter::default()
    }

    /// Adapter that names each view relative to the source-path directory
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
    pub(super) fn class_for(&self, source: &Source) -> (String, String) {
        let relative = self
            .source_path
            .as_ref()
            .and_then(|sp| relative_to_source_path(&source.name, sp));
        derive_fxg_class(relative.as_deref().unwrap_or(&source.name))
    }
}

/// Source name relative to the first source-path directory that contains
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
pub(super) const SPRITE_VISUAL_ELEMENT: &str = "spark.core.SpriteVisualElement";

/// Derive `(package, ClassName)` from an FXG source path (`fxg/views/x0.fxg`
/// → `fxg.views` + `x0`), mirroring `DocumentInfo` (package from relative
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

    // Slice 11 rung (b): catalog-free parse1 (own unit only).
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }
    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<crate::api::Parse1Prepared>> {
        self.two_phase_parse1_prepare(items, symbols, jobs)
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
        let (program, code, package, class, text) = self.generate_prologue(source, unit)?;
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
        let (deps, classes) = Self::wrapper_outputs(&text, &package, &class);
        self.write_wrapper_files(&package, &class, &code, &classes);
        for dep in deps {
            unit.add_dependency(dep);
        }
        unit.embed_classes.extend(classes);
        Ok(())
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

/// The `-interface.as` stub for a text-bearing view: the reference
/// `InterfaceDef` skeleton with the fixed ATE `_temp*` carrier vars.
pub(super) fn interface_source(package: &str, class: &str) -> String {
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
pub(super) fn graphic_dim(text: &str, name: &str) -> Option<String> {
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
