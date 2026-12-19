//! `FxgAdapter` generate split (slice 8): skeleton prologue +
//! post-finish text-wrapper deltas collected as records.

use super::FxgAdapter;
use super::fail;
use super::fxg::{SPRITE_VISUAL_ELEMENT, graphic_dim, interface_source};
use crate::{CompilationUnit, CompileError, Source, Stage};
use flex_as3::asc_lower::{emit_prepared, prepare_finish};
use flex_resolve::prepared::PreparedGenerate;
use std::fmt::Write as _;

impl FxgAdapter {
    /// Generate prologue: skeleton code + parse + generated text.
    pub(super) fn generate_prologue(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(asc_frontend::ast::Program, String, String, String, String), CompileError> {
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
        unit.generated.set_text(code.clone());
        Ok((program, code, package, class, text))
    }

    /// Text-wrapper outputs (deps + embed classes), pure.
    pub(super) fn wrapper_outputs(
        text: &str,
        package: &str,
        class: &str,
    ) -> (Vec<String>, Vec<crate::UnitEmbedClass>) {
        let wrappers = flex_media::fxg_text_wrappers(text.as_bytes(), package, class);
        let deps = wrappers.iter().map(|w| w.qualified_name.clone()).collect();
        let classes = wrappers
            .iter()
            .map(|w| crate::UnitEmbedClass {
                qname: flex_ids::QName::parse_any(&w.qualified_name),
                code: w.source.clone(),
                kind: crate::GeneratedKind::EmbedAsset,
            })
            .collect();
        (deps, classes)
    }

    /// Keep-generated write sites for skeleton + wrappers.
    pub(super) fn write_wrapper_files(
        &self,
        package: &str,
        class: &str,
        code: &str,
        classes: &[crate::UnitEmbedClass],
    ) {
        if let Some(config) = &self.keep_generated {
            let main = crate::codegen::generated_name(package, class, "-generated.as");
            let _ = crate::codegen::maybe_keep_generated(config, &main, false, code);
            for wrapper in classes {
                let path = format!("{}.as", wrapper.qname.to_string().replace('.', "/"));
                let _ = crate::codegen::maybe_keep_generated(config, &path, false, &wrapper.code);
            }
            if !classes.is_empty() {
                let name = crate::codegen::generated_name(package, class, "-interface.as");
                let interface = interface_source(package, class);
                let _ = crate::codegen::maybe_keep_generated(config, &name, false, &interface);
            }
        }
    }

    /// Slice-8 record half: prologue on a snapshot clone, shared
    /// prepare, then wrapper deltas appended after finish records.
    pub(super) fn prepare_generate(
        &self,
        source: &Source,
        unit: &CompilationUnit,
    ) -> Result<PreparedGenerate, CompileError> {
        let mut work = unit.clone();
        let (program, code, package, class, text) = self.generate_prologue(source, &mut work)?;
        let mut prepared = prepare_finish(source, &work, &program, &code, None)?;
        prepared.set_prologue_diff(unit, &work);
        let (deps, classes) = Self::wrapper_outputs(&text, &package, &class);
        self.write_wrapper_files(&package, &class, &code, &classes);
        for dep in deps {
            prepared.records.dep(&dep);
        }
        prepared.records.embed_classes.extend(classes);
        Ok(prepared)
    }

    /// Slice-8 emit half.
    pub(super) fn emit_prepared_unit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &PreparedGenerate,
    ) -> Result<(), CompileError> {
        let opts = crate::abc_emit::EmitOptions {
            keep_embed_metadata: self.keep_embed_metadata,
            ..Default::default()
        };
        emit_prepared(source, unit, prepared, opts)
    }
}
