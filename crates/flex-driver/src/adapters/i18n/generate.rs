//! `I18nAdapter` analyze/generate split halves (slice 8):
//! pass-1 analyze harvest (read-only snapshot) and the generate
//! prologue, shared by the serial trait methods and the batch
//! hooks. See `mxml/generate.rs` for the pattern.

use super::super::fail;
use super::I18nAdapter;
use super::props::PropEntry;
use super::{bundle_package, bundle_short_name, diag, emit_bundle_source_typed};
use crate::{CompilationUnit, CompileError, Source, Stage, SymbolTable};
use flex_as3::asc_lower::{emit_prepared, prepare_finish};
use flex_resolve::prepared::PreparedGenerate;

impl I18nAdapter {
    /// Analyze pass effects against a read-only snapshot (the
    /// trait `analyze` only ever read `symbols` here).
    pub(super) fn analyze_with(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
    ) -> Result<(), CompileError> {
        // Java `I18nCompiler.analyze2` transfers the ASC unit's
        // dependencies (`I18nCompiler.java:506-522`): harvest the
        // generated bundle program's referenced definitions the same
        // way `AscAdapter.analyze` does, so `ClassReference` imports
        // and the `ResourceBundle` superclass reach the link graph.
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, Stage::Analyze1, message))?;
            let parsed = self.memoized_parse(&text);
            let short = bundle_short_name(&source.name);
            let package = bundle_package(&source.name);
            let per_locale: Vec<(String, Vec<PropEntry>)> = self
                .locales
                .iter()
                .map(|locale| (locale.clone(), parsed.entries.clone()))
                .collect();
            let code = emit_bundle_source_typed(
                &package,
                &short,
                &per_locale,
                self.resource_hack,
                self.flex2_compatible,
            );
            if let Ok(program) = asc_frontend::parser::parse(&code) {
                let catalog = crate::resolve::SymbolCatalog::new(symbols);
                let mut resolver = asc_frontend::semantics::Resolver::new();
                resolver.add_source(&source.name, &program);
                for dep in resolver.referenced_definitions(Some(&catalog)) {
                    if !crate::resolve::is_wildcard_spec(&dep.qname) {
                        unit.deps.add_kinded(
                            flex_ids::QName::parse_any(&dep.qname),
                            flex_ids::DepKinds::from_codes(dep.kind.code()),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Generate prologue: bundle codegen + parse + generated text.
    pub(super) fn generate_prologue(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(asc_frontend::ast::Program, String), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let parsed = self.memoized_parse(&text);
        let _ = diag::prop_diagnostics(source, &text, &parsed)?;
        let short = bundle_short_name(&source.name);
        let package = bundle_package(&source.name);
        let per_locale: Vec<(String, Vec<PropEntry>)> = self
            .locales
            .iter()
            .map(|locale| (locale.clone(), parsed.entries.clone()))
            .collect();
        let code = emit_bundle_source_typed(
            &package,
            &short,
            &per_locale,
            self.resource_hack,
            self.flex2_compatible,
        );
        if let Some(config) = &self.keep_generated {
            // `FileUtils.writeClassToFile(generatedDir, packageName,
            // shortName + "_properties.as", code)`.
            let name = crate::codegen::generated_name(&package, &short, "_properties.as");
            let _ = crate::codegen::maybe_keep_generated(config, &name, false, &code);
        }
        let program = asc_frontend::parser::parse(&code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated.set_text(code.clone());
        Ok((program, code))
    }

    /// Slice-8 record half.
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
        let opts = crate::abc_emit::EmitOptions {
            keep_embed_metadata: self.keep_embed_metadata,
            ..Default::default()
        };
        emit_prepared(source, unit, prepared, opts)
    }
}
