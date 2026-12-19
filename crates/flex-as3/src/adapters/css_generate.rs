//! `CssAdapter` generate split (slice 8): see
//! `mxml/generate.rs` for the pattern. Serial path runs the
//! same prologue directly on the unit.

use super::CssAdapter;
use super::{fail, file_stem};
use crate::asc_lower::{emit_prepared, prepare_finish};
use flex_resolve::prepared::PreparedGenerate;
use flex_resolve::{CompilationUnit, CompileError, Source, Stage};

impl CssAdapter {
    /// Generate prologue: stylesheet parse/qualify/codegen +
    /// fonts record + generated-text capture. Unit-local writes.
    pub(super) fn generate_prologue(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(asc_frontend::ast::Program, String), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let mut sheet = flex_css::parse_stylesheet(&text);
        // `convertTypeSelector`: qualified type selectors resolve to
        // qualified class names through the namespace manifests (only
        // on the advanced arm — compat <= 3.0 also clears
        // `qualifiedTypeSelectors`, `CssCompiler.java:287-295`).
        if self.advanced
            && let Some(manifests) = &self.manifests
        {
            let resolve = |uri: &str, name: &str| manifests.resolve_class_name(uri, name);
            flex_css::r#gen::qualify_sheet(&mut sheet, &resolve);
        }
        let opts = flex_css::r#gen::CodegenOptions {
            module_name: file_stem(&source.name),
            advanced: self.advanced,
            ..flex_css::r#gen::CodegenOptions::default()
        };
        // Java mangling resolves embeds against the stylesheet's dir.
        let resolved_dir = flex_css::r#gen::absolute_parent_dir(&source.name);
        let output = flex_css::r#gen::emit_style_module(&sheet, &opts, resolved_dir.as_deref());
        if let Some(config) = &self.keep_generated {
            // `CssCompiler`: `<styleModuleName>-generated.as` flat in
            // the generated directory.
            let name = format!("{}-generated.as", file_stem(&source.name));
            let _ = flex_prelink::codegen::maybe_keep_generated(config, &name, false, &output.code);
        }
        // Framework references of the generated `StyleModule` are
        // recorded at parse1 (see there), matching the delegate
        // unit's parse1 census.
        // `@font-face` embeds feed the loader `fonts:` entry (Java
        // `processInitClass` collects every unit's DefineFonts, url
        // and system-font alike).
        let fonts = super::embed_source::loader_font_records(&sheet);
        if !fonts.is_empty() {
            unit.context.set("mxml.fonts", fonts.join(";"));
        }
        // Same ASC → ABC path as the other adapters: parse the emitted
        // `StyleModule` AS3 and emit real ABC.
        let program = asc_frontend::parser::parse(&output.code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated.set_text(output.code.clone());
        Ok((program, output.code.clone()))
    }

    /// Slice-8 record half: prologue on a snapshot clone.
    pub(super) fn prepare_generate(
        &self,
        source: &Source,
        unit: &CompilationUnit,
    ) -> Result<PreparedGenerate, CompileError> {
        let mut work = unit.clone();
        let (program, code) = self.generate_prologue(source, &mut work)?;
        let mut prepared = prepare_finish(source, &work, &program, &code, None)?;
        prepared.set_prologue_diff(unit, &work);
        Ok(prepared)
    }

    /// Slice-8 emit half.
    pub(super) fn emit_prepared_unit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &PreparedGenerate,
    ) -> Result<(), CompileError> {
        let opts = flex_resolve::abc_emit::EmitOptions {
            keep_embed_metadata: self.keep_embed_metadata,
            emit_source_name: Some(format!("{}-generated.as", file_stem(&source.name))),
            ..Default::default()
        };
        emit_prepared(source, unit, prepared, opts)
    }
}
