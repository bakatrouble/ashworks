//! `MxmlAdapter::parse1` body (slice 9 split): the probe
//! recording wrapper stays in `mod.rs`; this inherent method is
//! the recorded parse.

use super::super::{dotted, embed, fail, mxml_model};
use crate::{CompilationUnit, CompileError, Source, Stage};

impl super::MxmlAdapter {
    pub(super) fn parse1_inner(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        super::super::mxml_styles::check_mxml_styles(source, &text)?;
        let doc = self.parse_memoized(source, &text)?;
        // `MxmlScanner.processingInstruction` warnings ride the unit
        // diagnostics (file-level shape, printed in driver order).
        for data in &doc.pi_warnings {
            let path = embed::display_path(source);
            unit.diagnostics.push(format!(
                "{path}: Warning: Unexpected processing instruction encountered and will be ignored. Found: {data}"
            ));
        }
        super::super::mxml_script_src::validate_script_sources(source, &doc)?;
        // External `<fx:XML source="…">` files resolve at analysis time
        // (`SyntaxAnalyzer.analyze(XMLNode)`), before transcoding.
        let xml_errors = super::super::external_xml::validate_external_xml(source, &doc);
        if !xml_errors.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &xml_errors,
            ));
        }
        // Component-model collection (including builder attribute rules)
        // runs before transcoding/binding validation: the reference
        // builder rejects those initializers itself, so binding
        // analysis never sees them.
        let (package, class) = self.derive(&source.name);
        unit.add_definition(dotted(&package, &class));
        for import in mxml_model::script_imports(&doc) {
            // Wildcard specs never become deps (link-side package expansion
            // over-links); precise names are recomputed in `generate` over
            // the generated AS3. Explicit imports stay as the pre-generate
            // hint for source-path discovery.
            if !crate::resolve::is_wildcard_spec(&import) {
                unit.add_dependency(import);
            }
        }
        super::parse::seed_source_path_imports(&doc, &text, symbols, self.source_path.as_ref());
        unit.context.set("mxml.class", format!("{package}.{class}"));
        super::parse::harvest_root_attrs(
            unit,
            &doc,
            super::parse::absolute_source_path(source).as_deref(),
        );
        let unresolved = mxml_model::collect_component_model(
            unit,
            source,
            &text,
            &doc,
            symbols,
            self.source_path.as_ref(),
        );
        if !unresolved.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &unresolved,
            ));
        }
        self.record_frame_factory(&doc, unit, symbols);
        // Transcoding and binding validation run on the parsed document
        // (parse errors keep their existing shape and position in the
        // pipeline; these passes only fire on well-formed documents).
        embed::validate_mxml_embeds(source, &text, symbols)?;
        super::super::bindings::validate_mxml_bindings(
            source,
            &text,
            symbols,
            self.source_path.as_ref(),
            unit,
            self.show_binding_warnings && self.warnings,
        )?;
        Ok(())
    }
}
