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
use ash_resolve::{CompilationUnit, CompileError, Source, Stage};

impl MxmlAdapter {
    /// Catalog-free parse1 half; returns the parsed document.
    pub(super) fn parse1_prepare_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<ash_mxml::dom::Document, CompileError> {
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
                unit.diags.push_text(warning);
            }
        }
        style_result?;
        // `MxmlScanner.processingInstruction` warnings ride the unit
        // diagnostics (file-level shape, printed in driver order).
        for data in &doc.pi_warnings {
            let path = embed::display_path(source);
            unit.diags.push_text(format!(
                "{path}: Warning: Unexpected processing instruction encountered and will be ignored. Found: {data}"
            ));
        }
        let (script_warnings, script_result) =
            super::super::mxml_script_src::validate_script_sources(source, &text, &doc);
        let script_blocks = render_warnings(source, &text, &script_warnings);
        match script_result {
            Ok(()) => unit.diags.extend_texts(script_blocks),
            Err(err) => return Err(prepend_warning_blocks(err, &script_blocks)),
        }
        // External `<fx:XML source="…">` files resolve at analysis time
        // (`SyntaxAnalyzer.analyze(XMLNode)`), before transcoding.
        let (xml_errors, xml_warnings) =
            super::super::external_xml::validate_external_xml(source, &doc);
        let xml_blocks = render_warnings(source, &text, &xml_warnings);
        if !xml_errors.is_empty() {
            let err = mxml_model::render_validation_errors(source, &text, &xml_errors);
            return Err(prepend_warning_blocks(err, &xml_blocks));
        }
        unit.diags.extend_texts(xml_blocks);
        let (package, class) = self.derive(&source.name);
        unit.defs
            .add_top_level(ash_ids::QName::parse_any(&dotted(&package, &class)));
        for import in mxml_model::script_imports(&doc) {
            // Wildcard specs never become deps (link-side package expansion
            // over-links); precise names are recomputed in `generate` over
            // the generated AS3. Explicit imports stay as the pre-generate
            // hint for source-path discovery.
            if !ash_resolve::resolve::is_wildcard_spec(&import) {
                unit.deps.add(ash_ids::QName::parse_any(&import));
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
        symbols: &mut ash_resolve::SymbolTable,
        doc: &ash_mxml::dom::Document,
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
        let (unresolved, warning_blocks) = mxml_model::collect_component_model(
            unit,
            source,
            &text,
            doc,
            symbols,
            self.source_path.as_ref(),
        );
        if !unresolved.is_empty() {
            let err = mxml_model::render_validation_errors(source, &text, &unresolved);
            // Warnings already routed to unit diagnostics by the
            // prepare stage (PI/style/script/external-source) ride
            // the abort body too — the reference logs them inline
            // with the errors that follow.
            let mut prior: Vec<String> = unit.diags.texts().map(ToString::to_string).collect();
            unit.diags.list.clear();
            prior.extend(warning_blocks);
            return Err(prepend_warning_blocks(err, &prior));
        }
        unit.diags.extend_texts(warning_blocks);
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

/// Render `(line, message)` SyntaxAnalyzer warnings as generic
/// warning blocks (`report::generic`).
fn render_warnings(source: &Source, text: &str, warnings: &[(u32, String)]) -> Vec<String> {
    let path = embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    warnings
        .iter()
        .map(|(line, message)| {
            super::super::report::generic(
                &path,
                i32::try_from(*line).unwrap_or(i32::MAX),
                true,
                message,
                &lines,
            )
        })
        .collect()
}

/// Prepend already-rendered warning blocks to a diagnostics abort
/// body: the reference logs SyntaxAnalyzer warnings inline with the
/// errors that follow them (`SyntaxAnalyzer.log` has no severity
/// gate), and unit diagnostics do not survive a parse1 abort — so
/// the warnings ride the error body (exit count unchanged).
fn prepend_warning_blocks(err: CompileError, blocks: &[String]) -> CompileError {
    if blocks.is_empty() {
        return err;
    }
    match err {
        CompileError::ReportedDiagnostics {
            source,
            body,
            errors,
            records,
        } => {
            let normalized: Vec<String> = blocks
                .iter()
                .map(|b| {
                    if b.ends_with('\n') {
                        b.clone()
                    } else {
                        format!("{b}\n")
                    }
                })
                .collect();
            let mut combined = normalized.join("\n");
            combined.push('\n');
            combined.push_str(&body);
            CompileError::ReportedDiagnostics {
                source,
                body: combined,
                errors,
                records,
            }
        }
        other => other,
    }
}
