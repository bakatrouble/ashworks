//! `MxmlAdapter::parse1` split (slice 12, rung a): the
//! catalog-free half (document parse and checks, own
//! definition, script-import deps, root-attr harvest)
//! returns the parsed document as the two-phase payload;
//! the tail holds every symbol-table read (source-path
//! seeding mutates the table serially in replay) plus
//! component-model collection and embed/binding
//! validation. The trait `parse1` composes prepare+tail
//! (serial/batch paths unchanged); the tail reloads the
//! source text, as `parse2` does elsewhere.

use super::super::embed;
use super::super::mxml_model;
use super::super::{dotted, fail};
use super::MxmlAdapter;
use super::parse::{absolute_source_path, harvest_root_attrs};
use crate::{CompilationUnit, CompileError, Source, Stage};

impl MxmlAdapter {
    /// Catalog-free parse1 half; returns the parsed document.
    pub(super) fn parse1_prepare_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<flex_mxml::dom::Document, CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let doc = (*self.parse_memoized(source, &text)?).clone();
        // Style checks run after the DOM parse (`InterfaceCompiler.
        // parseMXML` scans/grammars first; `SyntaxAnalyzer` analysis
        // follows), so a grammar rejection pre-empts CSS diagnostics
        // exactly like the reference.
        let (style_warnings, style_result) =
            super::super::mxml_styles::check_mxml_styles(source, &text);
        if style_result.is_ok() {
            for warning in style_warnings {
                unit.diagnostics.push(warning);
            }
        }
        style_result?;
        // `MxmlScanner.processingInstruction` warnings ride the unit
        // diagnostics (file-level shape, printed in driver order).
        for data in &doc.pi_warnings {
            let path = embed::display_path(source);
            unit.diagnostics.push(format!(
                "{path}: Warning: Unexpected processing instruction encountered and will be ignored. Found: {data}"
            ));
        }
        let (script_warnings, script_result) =
            super::super::mxml_script_src::validate_script_sources(source, &text, &doc);
        {
            let path = embed::display_path(source);
            let lines: Vec<&str> = text.lines().collect();
            for (line, message) in &script_warnings {
                unit.diagnostics.push(super::super::report::generic(
                    &path,
                    i32::try_from(*line).unwrap_or(i32::MAX),
                    true,
                    message,
                    &lines,
                ));
            }
        }
        script_result?;
        // External `<fx:XML source="…">` files resolve at analysis time
        // (`SyntaxAnalyzer.analyze(XMLNode)`), before transcoding.
        let (xml_errors, xml_warnings) =
            super::super::external_xml::validate_external_xml(source, &doc);
        {
            let path = embed::display_path(source);
            let lines: Vec<&str> = text.lines().collect();
            for (line, message) in &xml_warnings {
                unit.diagnostics.push(super::super::report::generic(
                    &path,
                    i32::try_from(*line).unwrap_or(i32::MAX),
                    true,
                    message,
                    &lines,
                ));
            }
        }
        if !xml_errors.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &xml_errors,
            ));
        }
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
        unit.context.set("mxml.class", format!("{package}.{class}"));
        harvest_root_attrs(unit, &doc, absolute_source_path(source).as_deref());
        Ok(doc)
    }

    /// Catalog tail: source-path seeding (serial mutation),
    /// component-model collection, frame-factory record,
    /// embed/binding validation — in serial order.
    pub(super) fn parse1_tail_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
        doc: &flex_mxml::dom::Document,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        super::seed_imports::seed_source_path_imports(
            doc,
            &text,
            symbols,
            self.source_path.as_ref(),
        );
        // Component-model collection (including builder attribute rules)
        // runs before transcoding/binding validation: the reference
        // builder rejects those initializers itself, so binding
        // analysis never sees them.
        let unresolved = mxml_model::collect_component_model(
            unit,
            source,
            &text,
            doc,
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
        self.record_frame_factory(doc, unit, symbols);
        // Transcoding and binding validation run on the parsed document
        // (parse errors keep their existing shape and position in the
        // pipeline; these passes only fire on well-formed documents).
        embed::validate_mxml_embeds(
            source,
            &text,
            symbols,
            &self.defines,
            self.source_path.as_ref(),
        )?;
        super::super::bindings::validate_mxml_bindings(
            source,
            &text,
            symbols,
            self.source_path.as_ref(),
            unit,
            self.show_binding_warnings && self.warnings,
            self.strict,
            &self.defines,
        )?;
        Ok(())
    }
}
