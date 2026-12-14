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
    /// `-keep-generated-actionscript` config (`ImplementationCompiler` /
    /// `InterfaceCompiler` write sites); `None` writes nothing.
    keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.debug`: debug names/metadata and `Debug*` ops (with
    /// generated lines mapped back to MXML lines) for generated units.
    debug: bool,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
    /// ABC cache: package-function dep filter (see ASC adapter).
    abc: crate::resolve::AbcCache,
    /// Compile target name (`MxmlDocument.getIsMain()`).
    main_source: Option<String>,
}

mod deps_refresh;
mod parse;
mod renderer_units;
use renderer_units::record_generated_context;

use super::asc_lower::finish_generate_with;
use super::embed;
use super::mxml_model;
use super::{dotted, fail};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use parse::parse_all_mxml;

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
            keep_generated: None,
            debug: false,
            keep_embed_metadata: false,
            abc: crate::resolve::AbcCache::new(),
            main_source: None,
        }
    }
    /// `(package, class)` for `source_name`, relativized to the
    /// source-path roots when present (`DocumentInfo` semantics).
    fn derive(&self, source_name: &str) -> (String, String) {
        match &self.source_path {
            Some(path) => mxml_model::derive_mxml_class_in(source_name, &path.directories),
            None => mxml_model::derive_mxml_class(source_name),
        }
    }

    /// Set the compile target name for `getIsMain()` gating.
    #[must_use]
    pub fn with_main_source(mut self, source: String) -> Self {
        self.main_source = Some(source);
        self
    }
    #[must_use]
    pub fn with_debug(mut self, debug: bool) -> Self {
        self.debug = debug;
        self
    }
    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }
    /// Adapter that also writes kept generated sources (main +
    /// interface) under `-keep-generated-actionscript`.
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }
    /// Write the kept implementation + interface sources for one MXML
    /// unit (`ImplementationCompiler` / `InterfaceCompiler` write
    /// sites), when `-keep-generated-actionscript` is on.
    fn write_kept(
        &self,
        package: &str,
        class: &str,
        text: &str,
        opts: &flex_mxml::r#gen::GenOptions,
        code: &str,
    ) {
        let Some(config) = &self.keep_generated else {
            return;
        };
        let main = crate::codegen::generated_name(package, class, "-generated.as");
        let _ = crate::codegen::maybe_keep_generated(config, &main, true, code);
        if let Ok(doc) = flex_mxml::parser::parse(text)
            && let Ok(interface) = flex_mxml::generate_interface(&doc, opts)
        {
            let name = crate::codegen::generated_name(package, class, "-interface.as");
            let _ = crate::codegen::maybe_keep_generated(config, &name, false, &interface);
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
        super::mxml_styles::check_mxml_styles(source, &text)?;
        let doc = parse_all_mxml(source, &text)?;
        // `MxmlScanner.processingInstruction` warnings ride the unit
        // diagnostics (file-level shape, printed in driver order).
        for data in &doc.pi_warnings {
            let path = embed::display_path(source);
            unit.diagnostics.push(format!(
                "{path}: Warning: Unexpected processing instruction encountered and will be ignored. Found: {data}"
            ));
        }
        super::mxml_script_src::validate_script_sources(source, &doc)?;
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
        parse::harvest_root_attrs(unit, &doc);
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
        // Loader-root decision input: the root superclass's harvested
        // `[Frame(factoryClass=…)]` value (`TypeTable.getLoaderClass`,
        // `TypeTable.java:654-664`; consumed by `DocumentBuilder.
        // generateLoaderInfo` and the PreLink loader batch). Recorded
        // (possibly empty) so the PreLink main-role pass never falls
        // back to the root tag's local name.
        {
            use flex_mxml::r#gen::ComponentModel as _;
            let root_class = match &doc.root {
                flex_mxml::dom::Node::Application { tag, .. } => {
                    flex_mxml::r#gen::resolve_tag_class(tag, None)
                }
                _ => None,
            };
            let factory = root_class.as_ref().and_then(|root_class| {
                mxml_model::shared_model(unit)
                    .and_then(|model| model.component_info(root_class))
                    .and_then(|info| info.frame_factory_class)
                    .or_else(|| {
                        // No SWC census row (source-defined superclass):
                        // scrape the definition source's own `[Frame]`
                        // metadata, as the type table would read it.
                        let tables =
                            crate::resolve::AbcMemberTables::new(symbols, &self.abc);
                        let (location, _) = tables.owner_def(root_class)?;
                        let text = std::fs::read_to_string(&location).ok()?;
                        crate::codegen::scrape_frame_factory_class(&text)
                    })
            });
            unit.context
                .set("mxml.frame_factory", factory.unwrap_or_default());
        }
        // Transcoding and binding validation run on the parsed document
        // (parse errors keep their existing shape and position in the
        // pipeline; these passes only fire on well-formed documents).
        embed::validate_mxml_embeds(source, &text, symbols)?;
        super::bindings::validate_mxml_bindings(source, &text, symbols, unit)?;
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

    #[allow(
        clippy::too_many_lines,
        reason = "single MXML generate pass (parse, codegen, renderer units, deps, emit)"
    )]
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let (package, class) = self.derive(&source.name);
        let mut opts = flex_mxml::r#gen::GenOptions::new(&package, &class);
        if let Some(base) = parse::absolute_source_path(source) {
            opts = opts.with_embed_base(&base);
        }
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
            opts = opts.with_package_classes(flex_mxml::r#gen::PackageClassCheck::new(
                move |qname: &str| {
                    let found = source_path.find_file(qname).is_some();
                    if found && let Ok(mut classes) = sink.lock() {
                        classes.push(qname.to_string());
                    }
                    found
                },
            ));
        }
        opts.renderer_source = renderer_units::renderer_source(self.source_path.clone());
        if self
            .main_source
            .as_deref()
            .is_some_and(|m| m != source.name)
        {
            opts = opts.with_secondary_document();
        }
        let generated = match flex_mxml::r#gen::parse_and_generate(&text, &opts) {
            Ok(generated) => generated,
            Err(err) => return Err(parse::generate_error(source, &text, err)),
        };
        self.write_kept(&package, &class, &text, &opts, &generated.code);
        if let Ok(classes) = resolved.lock() {
            for class in classes.iter() {
                unit.add_dependency(class.clone());
            }
        }
        // The generated AS3 feeds the same ASC → ABC path: parse it and emit
        // real ABC (like `MxmlCompiler` delegating to `As3Compiler`).
        let program = super::gen_errors::parse_generated(source, &text, &generated)?;
        // Binding signal for the PreLink watcher-setup unit: our MXML
        // emitter materializes `…WatcherSetupUtil` references (static
        // `_watcherSetupUtil` + `getDefinitionByName("…WatcherSetupUtil")`)
        // exactly when the document has bindings — the same condition
        // `DataBindingExtension` uses to generate the util class.
        if generated.code.contains("WatcherSetupUtil") {
            unit.context.set("mxml.has_bindings", "true");
            // The util is only string-referenced from the generated
            // code (`getDefinitionByName`); link it like the `[Frame]`
            // extra classes below so reachability keeps the unit.
            unit.add_dependency(crate::codegen::watcher_setup_class(&package, &class));
        }
        record_generated_context(unit, &generated);
        unit.generated_text = Some(generated.code.clone());
        // `@Resource` directives lower to `[ResourceBundle("B")]` metadata on
        // the generated document class (`ImplementationGenerator.generateAtResources`,
        // `ImplementationGenerator.java:558-566`; `ClassDef.vm:50-53`). The
        // ASC analyzer records each such name in `unit.resourceBundleHistory`
        // (`SyntaxTreeEvaluator.processResourceBundle`,
        // `SyntaxTreeEvaluator.java:367-379`), which PreLink unions into the
        // loader's `compiledResourceBundleNames`
        // (`PreLink.processResourceBundleNames`, `PreLink.java:848-857`).
        // The MXML generate phase feeds ASC directly for ABC emission, so
        // scrape the generated source here as the ASC adapter does for plain
        // sources (`adapters/asc/mod.rs:150-161`).
        for name in crate::codegen::scrape_resource_bundles(&generated.code) {
            unit.add_resource_bundle(name);
        }
        unit.record_frame_metadata(&generated.code);
        // Application roots (their generated `[Frame(extraClass=_X_FlexInit)]`
        // marks them) reference their `_X_Styles` class from the document,
        // and the frame edge to their `_X_FlexInit` class (reference
        // `Main.mxml` dep edge). The styles class is also a frame seed
        // (`StylesContainer` adds it to the unit's `extraClasses`, next to
        // the `[Frame]` FlexInit entry `record_frame_metadata` recorded),
        // so the frame traverse visits it right after the main def
        // instead of behind the main unit's whole dependency queue.
        let (_, root_class) = self.derive(&source.name);
        if generated
            .code
            .contains(&format!("[Frame(extraClass=\"_{root_class}_FlexInit\")]"))
        {
            unit.add_dependency(crate::codegen::styles_class(&root_class));
            unit.add_extra_class(crate::codegen::styles_class(&root_class));
            unit.add_dependency(crate::codegen::flex_init_class(&root_class));
        }
        // Per-use refresh over the generated AS3 (see deps_refresh).
        deps_refresh::refresh_mxml_dependencies(
            unit,
            &program,
            &source.name,
            symbols,
            &|qname| self.abc.is_package_function(symbols, qname),
            &resolved,
            &generated.code,
            &package,
            &class,
            &root_class,
        );
        // `AbstractBuilder.java:265` / `TextParser.java:447-451`: class-ref
        // style values import their class; keep the dep after the refresh.
        for class in &generated.class_refs {
            unit.add_dependency(class.clone());
        }
        renderer_units::record(unit, &generated);
        finish_generate_with(
            source,
            unit,
            &program,
            &generated.code,
            crate::abc_emit::EmitOptions {
                debug: self.debug,
                debug_line_map: self
                    .debug
                    .then(|| super::gen_errors::debug_line_map(&text, &generated)),
                mxml_document: true,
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
