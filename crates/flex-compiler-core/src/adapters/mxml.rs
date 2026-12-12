//! `MxmlCompiler` adapter: real `flex-mxml` parse plus DOM-to-AS3 codegen.

/// `MxmlCompiler` codegen path (slot [`CompilerSlot::Mxml`]).
///
/// `parse1` runs the real `flex-mxml` parser and records the document QName
/// plus `Script` imports. `generate` runs the real hand-rolled DOM-to-AS3
/// emitters (the `ClassDef.vm` port).
///
/// Analyze phases are no-ops here: MXML analysis runs over the *generated*
/// AS3 through the ASC adapter, exactly like `MxmlCompiler` delegating to
/// `As3Compiler` post-codegen.
#[derive(Debug, Default)]
pub struct MxmlAdapter {
    /// Source path used to answer package-form child tags (`<f:x0/>` under
    /// `fxg.views.*`); `None` keeps those tags unresolvable.
    source_path: Option<crate::SourcePath>,
}

use super::asc_lower::finish_generate;
use super::embed;
use super::mxml_model;
use super::{asc_dependency_qnames, dotted, fail};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

impl MxmlAdapter {
    #[must_use]
    pub fn new() -> Self {
        MxmlAdapter::default()
    }

    /// Adapter that resolves package-form component tags through the
    /// driver's source path (`.as`, `.mxml`, `.fxg` implementations).
    #[must_use]
    pub fn with_source_path(source_path: crate::SourcePath) -> Self {
        MxmlAdapter {
            source_path: Some(source_path),
        }
    }
}

impl SubCompiler for MxmlAdapter {
    fn name(&self) -> &'static str {
        "mxml"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Mxml
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::MXML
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
        check_mxml_styles(source, &text)?;
        let doc = parse_all_mxml(source, &text)?;
        // External `<fx:XML source="…">` files resolve at analysis time
        // (`SyntaxAnalyzer.analyze(XMLNode)`), before transcoding.
        let xml_errors = super::external_xml::validate_external_xml(source, &doc);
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
        let (package, class) = mxml_model::derive_mxml_class(&source.name);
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
        // Root tag local name (`Application`, `Module`, `VBox`, …) for the
        // PreLink loader decision (approximation of the superclass
        // `[Frame(factoryClass)]` lookup through the type table).
        unit.context.set(
            "mxml.root_local",
            mxml_model::mxml_root_local(&doc).unwrap_or_default(),
        );
        let unresolved =
            mxml_model::collect_component_model(unit, &doc, symbols, self.source_path.clone());
        if !unresolved.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &unresolved,
            ));
        }
        // Transcoding and binding validation run on the parsed document
        // (parse errors keep their existing shape and position in the
        // pipeline; these passes only fire on well-formed documents).
        embed::validate_mxml_embeds(source, &text, symbols)?;
        super::bindings::validate_mxml_bindings(source, &text, symbols)?;
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        // Re-parse to validate, mirroring the ASC adapter's tree release.
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse2, message))?;
        parse_all_mxml(source, &text).map(|_| {
            unit.context.set("mxml.parse2", "ok");
        })
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Runs over generated AS3 via the ASC pipeline in the real driver.
        Ok(())
    }

    fn generate(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let (package, class) = mxml_model::derive_mxml_class(&source.name);
        let mut opts = flex_mxml::gen::GenOptions::new(&package, &class);
        // Component type table for attribute validation, built in
        // `parse1` (absent keeps the unchecked lowering).
        if let Some(model) = mxml_model::shared_model(unit) {
            opts.component_model = Some(model);
        }
        // Package-form child classes the source path provides (`<f:x0/>` →
        // `fxg.views.x0`) are dependencies of this unit: the reference links
        // them through the generated code's references, so the reach walk
        // and the movie asset block must see them.
        let resolved: std::sync::Arc<std::sync::Mutex<Vec<String>>> = std::sync::Arc::default();
        if let Some(source_path) = self.source_path.clone() {
            let sink = std::sync::Arc::clone(&resolved);
            opts = opts.with_package_classes(flex_mxml::gen::PackageClassCheck::new(
                move |qname: &str| {
                    let found = source_path.find_file(qname).is_some();
                    if found {
                        if let Ok(mut classes) = sink.lock() {
                            classes.push(qname.to_string());
                        }
                    }
                    found
                },
            ));
        }
        let generated = match flex_mxml::gen::parse_and_generate(&text, &opts) {
            Ok(generated) => generated,
            Err(flex_mxml::gen::GenError::Validation { errors }) => {
                return Err(mxml_model::render_validation_errors(source, &text, &errors));
            }
            Err(err) => return Err(fail(source, Stage::Generate, err.to_string())),
        };
        if let Ok(classes) = resolved.lock() {
            for class in classes.iter() {
                unit.add_dependency(class.clone());
            }
        }
        // The generated AS3 feeds the same ASC → ABC path: parse it and emit
        // real ABC (like `MxmlCompiler` delegating to `As3Compiler`).
        let program = asc_frontend::parser::parse(&generated.code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        // Binding signal for the PreLink watcher-setup unit: our MXML
        // emitter materializes `…WatcherSetupUtil` references (static
        // `_watcherSetupUtil` + `getDefinitionByName("…WatcherSetupUtil")`)
        // exactly when the document has bindings — the same condition
        // `DataBindingExtension` uses to generate the util class.
        if generated.code.contains("WatcherSetupUtil") {
            unit.context.set("mxml.has_bindings", "true");
        }
        unit.generated_text = Some(generated.code.clone());
        unit.record_frame_metadata(&generated.code);
        // Application roots (their generated `[Frame(extraClass=_X_FlexInit)]`
        // marks them) reference their `_X_Styles` class from the document,
        // and the frame edge to their `_X_FlexInit` class (reference
        // `Main.mxml` dep edge).
        let (_, root_class) = mxml_model::derive_mxml_class(&source.name);
        if generated
            .code
            .contains(&format!("[Frame(extraClass=\"_{root_class}_FlexInit\")]"))
        {
            unit.add_dependency(crate::generated::styles_class(&root_class));
            unit.add_dependency(crate::generated::flex_init_class(&root_class));
        }
        // Per-use refresh over the generated AS3 (component refs plus the
        // embedded script bodies): drops stale wildcard specs, keeps the
        // existing explicit hints, adds exactly the referenced QNames.
        unit.dependencies
            .retain(|dep| !crate::resolve::is_wildcard_spec(dep));
        for dep in asc_dependency_qnames(&program, &source.name, None) {
            unit.add_dependency(dep);
        }
        finish_generate(source, unit, &program, &generated.code)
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

/// Parse MXML with element-level recovery (`parse_all`): every sibling
/// error is reported in reference order instead of bailing on the first.
/// Blocks use the file-level `{path}: Error: {msg}` shape (positions ride
/// the builder diagnostics, which own the type table); the exit code is
/// the `Error:` count. One exception: the `quick-xml` prolog rejection
/// has a known position a priori (content before the root is always line
/// 1, column 1), so it renders the reference block exactly —
/// `{path}(1): col: 1 Error: Content is not allowed in prolog.` plus the
/// offending first line and caret — the same shape `drive.rs` uses for
/// prolog failures that surface at the driver stage. Without this the
/// adapter's file-level shape pre-empts the reference block (the
/// `list-with-mxml-binding` e2e row proves it).
fn parse_all_mxml(source: &Source, text: &str) -> Result<flex_mxml::dom::Document, CompileError> {
    match flex_mxml::parser::parse_all(text) {
        Ok(doc) => Ok(doc),
        Err(errors) => {
            let path = embed::display_path(source);
            let first = text.lines().next().unwrap_or("");
            let lines: Vec<&str> = text.lines().collect();
            let excerpt = |line: u32| {
                lines
                    .get(line.saturating_sub(1) as usize)
                    .copied()
                    .unwrap_or("")
            };
            let blocks: Vec<String> = errors
                .iter()
                .map(|error| {
                    use flex_mxml::parser::ParseError;
                    let message = error.to_string();
                    match error {
                        ParseError::Xml(msg)
                            if msg.to_lowercase().contains("content is not allowed in prolog") =>
                        {
                            format!(
                                "{path}(1): col: 1 Error: Content is not allowed in prolog.\n\n{first}\n^\n"
                            )
                        }
                        ParseError::WhitespaceBeforePi { line, col } => {
                            super::report::embed_block(
                                &path,
                                *line,
                                Some(*col),
                                &message,
                                excerpt(*line),
                            )
                        }
                        ParseError::ConflictingLanguageNamespace { line, col, .. }
                        | ParseError::InlineSecondRoot { line, col, .. } => super::report::asc_block(
                            &path,
                            *line,
                            *col,
                            &message,
                            excerpt(*line),
                        ),
                        ParseError::ClassNameInvalid { line }
                        | ParseError::ClassNameSpecifiedMoreThanOnce { line }
                        | ParseError::DefinitionNameRequired { line } => {
                            super::report::generic(&path, i32::try_from(*line).unwrap_or(i32::MAX), false, &message, &lines)
                        }
                        _ => format!("{path}: Error: {error}\n"),
                    }
                })
                .collect();
            Err(CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body: super::report::join_blocks(&blocks),
                errors: blocks.len(),
            })
        }
    }
}

/// Validate inline `<fx:Style>` / `<mx:Style>` blocks with the
/// document-mode CSS check (`StyleSheet.parse(mxmlPath, …)` semantics).
/// Reference-fidelity errors abort the compile with pre-rendered blocks.
fn check_mxml_styles(source: &Source, text: &str) -> Result<(), CompileError> {
    use flex_css::CheckLevel;
    let path = embed::display_path(source);
    let file_lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<String> = Vec::new();
    let mut errors = 0usize;
    for (style_text, tag_line) in style_blocks(text) {
        // Style text starts mid-`tag_line` (right after `>`), so style
        // line L maps to file line `tag_line + L - 1`.
        let check =
            flex_css::check_stylesheet(&style_text, true, i32::try_from(tag_line).unwrap_or(0) - 1);
        for diag in &check.diags {
            if diag.level == CheckLevel::Error {
                errors += 1;
            }
            blocks.push(if diag.sac {
                embed::css_error_block(&path, &file_lines, diag)
            } else {
                embed::generic_block(&path, &file_lines, diag)
            });
        }
        if check.parse_error {
            errors += 1;
            blocks.push(super::report::stylesheet_parse_error(
                &path,
                Some((
                    i32::try_from(tag_line).unwrap_or(i32::MAX),
                    file_lines
                        .get(tag_line.saturating_sub(1))
                        .copied()
                        .unwrap_or(""),
                )),
            ));
        }
    }
    if errors > 0 {
        return Err(embed::css_diagnostics_error(source, &blocks, errors));
    }
    Ok(())
}

/// Extract `(inner text, 1-based tag line)` for each inline style block.
/// Blocks with a `source=` attribute are external and skipped.
fn style_blocks(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut search = 0usize;
    while let Some(open) = find_style_open(&text[search..]) {
        let abs_open = search + open;
        let tag_line = text[..abs_open].bytes().filter(|&b| b == b'\n').count() + 1;
        let after = &text[abs_open..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        search = abs_open + tag_end + 1;
        if tag.contains("source=") || tag.contains("source =") {
            continue;
        }
        let inner_start = search;
        let Some(close_rel) = text[inner_start..].find("</") else {
            break;
        };
        let inner = text[inner_start..inner_start + close_rel].to_string();
        search = inner_start + close_rel;
        out.push((inner, tag_line));
    }
    out
}

/// Offset of `<fx:Style` or `<mx:Style` (with or without attributes) in the
/// haystack, if any.
fn find_style_open(haystack: &str) -> Option<usize> {
    let fx = haystack.find("<fx:Style");
    let mx = haystack.find("<mx:Style");
    match (fx, mx) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}
