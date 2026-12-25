//! `MxmlAdapter` generate split: record prologue
//! (DOM-to-AS3 codegen, generated-script checks, dependency
//! refresh, renderer recording) collected as clone-diff deltas,
//! plus the emit half. The serial path runs the same prologue
//! directly on the unit (`mod.rs` `generate`), so behavior is
//! identical by construction; the parallel prepare runs it on
//! a snapshot clone and diffs (see `asc_lower::records`).

use super::super::fail;
use super::MxmlAdapter;
use super::deps_refresh;
use super::parse;
use super::renderer_units;
use crate::asc_lower::{emit_prepared, prepare_finish};
use ash_resolve::prepared::PreparedGenerate;
use ash_resolve::{CompilationUnit, CompileError, Source, Stage, SymbolTable};

/// Prologue output: generated program, its text, debug remap.
type PrologueOutput = (
    ash_asc_parser::ast::Program,
    String,
    Option<Vec<Option<u32>>>,
);

/// Move the binding warnings stashed on the unit context into unit
/// diagnostics with their typed records.
fn append_binding_warnings(unit: &mut CompilationUnit) {
    if let Some(joined) = unit.context.attributes.remove("mxml.binding_warnings") {
        let records: Vec<ash_resolve::ReportedRecord> = unit
            .context
            .attributes
            .remove("mxml.binding_warning_records")
            .and_then(|encoded| serde_json::from_str(&encoded).ok())
            .unwrap_or_default();
        for (index, text) in joined.split('\0').enumerate() {
            match records.get(index) {
                Some(record) => unit.diags.push_record(text.to_string(), record.clone()),
                None => unit.diags.push_text(text.to_string()),
            }
        }
    }
}

impl MxmlAdapter {
    /// GenOptions + resolved-package-class sink setup.
    fn gen_options(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        package: &str,
        class: &str,
    ) -> (
        ash_mxml::r#gen::GenOptions,
        std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) {
        let mut opts = ash_mxml::r#gen::GenOptions::new(package, class);
        if let Some(base) = parse::absolute_source_path(source) {
            opts = opts.with_embed_base(&base);
        }
        if let Some(model) = super::super::mxml_model::shared_model(unit) {
            opts.component_model = Some(model);
        }
        let resolved: std::sync::Arc<std::sync::Mutex<Vec<String>>> = std::sync::Arc::default();
        if let Some(source_path) = self.source_path.clone() {
            let sink = std::sync::Arc::clone(&resolved);
            opts = opts.with_package_classes(ash_mxml::r#gen::PackageClassCheck::new(
                move |qname: &str| {
                    let found = matches!(source_path.find_file(qname), Ok(Some(_)));
                    if found && let Ok(mut classes) = sink.lock() {
                        classes.push(qname.to_string());
                    }
                    found
                },
            ));
        }
        opts.renderer_source = renderer_units::renderer_source(self.source_path.clone());
        opts = opts.with_compiling_for_air(self.compiling_for_air);
        if self
            .main_source
            .as_deref()
            .is_some_and(|m| m != source.name)
        {
            opts = opts.with_secondary_document();
        }
        (opts, resolved)
    }

    /// Generate prologue: everything before the shared ABC tail.
    /// Mutates only `unit`; reads the symbol snapshot, source
    /// path, and ABC cache. Returns the generated program, its
    /// text, and the debug line remap.
    pub(super) fn generate_prologue(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
    ) -> Result<PrologueOutput, CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let (package, class) = self.derive(&source.name);
        let (opts, resolved) = self.gen_options(source, unit, &package, &class);
        // Parse once so external `<fx:Model source="…">` payloads
        // can substitute their roots before codegen (the reference
        // loads them at analysis time, `SyntaxAnalyzer.analyze
        // (ModelNode)`); generation then runs over the same DOM.
        // Element-level recovery (`parse_all_mxml`, the parse1/parse2
        // shape): a direct `generate` call on a malformed document
        // reports every sibling error instead of bailing on the first.
        let mut doc = (*self.parse_memoized(source, &text)?).clone();
        super::super::external_xml::substitute_model_sources(source, &mut doc);
        let generated = match ash_mxml::r#gen::generate(&doc, &opts) {
            Ok(generated) => generated,
            Err(err) => return Err(parse::generate_error(source, &text, err)),
        };
        self.write_kept(&package, &class, &text, &opts, &generated.code);
        if let Ok(classes) = resolved.lock() {
            for class in classes.iter() {
                unit.deps.add(ash_ids::QName::parse_any(class));
            }
        }
        // The generated AS3 feeds the same ASC → ABC path: parse it and emit
        // real ABC (like `MxmlCompiler` delegating to `As3Compiler`).
        let program =
            super::super::gen_errors::parse_generated(source, &text, &generated, &self.defines)?;
        // ASC analysis over the generated class (`ImplementationCompiler
        // .analyze*`, `ImplementationCompiler.java:296-348`): script
        // diagnostics surface remapped to MXML lines; generated-only
        // diagnostics stay silent (the generator is correct by
        // construction and the port resolver is incomplete there),
        // except read-only/const/possibly-undefined stores
        // (`PropertyIsReadOnly` / `InaccessiblePropertyReference` /
        // `AssignmentToConstVar` / `StrictUndefinedProperty` from
        // `ConstantEvaluator`): a two-way binding whose source is
        // getter-only, const, or not a slot on the destination
        // receiver is a user error in the reference, surfaced
        // through the compile-only line map at the assignment
        // sites.
        super::super::gen_scripts::check_generated_scripts(
            super::super::gen_scripts::GeneratedScriptInput {
                source,
                text: &text,
                generated: &generated,
                program: &program,
                source_path: self.source_path.as_ref(),
                keep_generated: self
                    .keep_generated
                    .as_ref()
                    .is_some_and(|config| config.keep_generated),
            },
            symbols,
            &self.abc,
            self.strict,
            !self.debug,
            unit,
        )?;
        // Binding warnings stashed by `validate_mxml_bindings`
        // (`DataBindingFirstPassEvaluator`) print after the ASC
        // lint warnings above, matching the reference pass order.
        append_binding_warnings(unit);
        // Binding signal for the PreLink watcher-setup unit: the
        // generation event itself (`DataBindingExtension.java:153-160`
        // generates the util when the binding-info list is non-empty),
        // carried on `Generated::has_bindings` — never re-derived from
        // the emitted text.
        if generated.has_bindings {
            unit.context.set("mxml.has_bindings", "true");
            // The util is only string-referenced from the generated
            // code (`getDefinitionByName`); link it like the `[Frame]`
            // extra classes below so reachability keeps the unit.
            unit.deps.add(ash_ids::QName::parse_any(
                &ash_prelink::codegen::watcher_setup_class(&package, &class),
            ));
        }
        super::record_generated_context(unit, &generated);
        unit.generated.set_text(generated.code.clone());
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
        for name in ash_prelink::codegen::scrape_resource_bundles(&generated.code) {
            unit.assets
                .add_resource_bundle(ash_ids::QName::from_parts("", &name));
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
            unit.deps.add(ash_ids::QName::parse_any(
                &ash_prelink::codegen::styles_class(&root_class),
            ));
            unit.defs.add_extra_class(ash_ids::QName::parse_any(
                &ash_prelink::codegen::styles_class(&root_class),
            ));
            unit.deps.add(ash_ids::QName::parse_any(
                &ash_prelink::codegen::flex_init_class(&root_class),
            ));
        }
        // Per-use refresh over the generated AS3 (see deps_refresh).
        deps_refresh::refresh_mxml_dependencies(
            unit,
            &program,
            &source.name,
            symbols,
            self.source_path.as_ref(),
            &|qname| self.abc.is_package_function(symbols, qname),
            &resolved,
            &generated.code,
            generated.has_bindings,
            &package,
            &class,
            &root_class,
        );
        // `AbstractBuilder.java:265` / `TextParser.java:447-451`: class-ref
        // style values import their class; keep the dep after the refresh.
        for class in &generated.class_refs {
            unit.deps.add(ash_ids::QName::parse_any(class));
        }
        renderer_units::record(unit, &generated, self.source_path.as_ref());
        let debug_line_map = self
            .debug
            .then(|| super::super::gen_errors::debug_line_map(&text, &generated));
        Ok((program, generated.code.clone(), debug_line_map))
    }

    /// Emission options for the generated document class.
    pub(super) fn emit_options(
        &self,
        debug_line_map: Option<Vec<Option<u32>>>,
    ) -> ash_resolve::abc_emit::EmitOptions {
        ash_resolve::abc_emit::EmitOptions {
            strict: self.strict,
            debug: self.debug,
            // `MetaDataEvaluator(debug, !optimize)`
            // (`As3Compiler.java:678-679`).
            go_to_file: !self.optimize,
            debug_line_map,
            // AST-built document units only: `-keep-generated-
            // actionscript` forces AST generation off
            // (`CompilerConfiguration.java:1067-1071`), and the
            // document then compiles from its generated text
            // (`ImplementationCompiler.java:200-225`), taking the
            // plain-.as namespace-variable kind.
            mxml_document: !self
                .keep_generated
                .as_ref()
                .is_some_and(|config| config.keep_generated),
            keep_embed_metadata: self.keep_embed_metadata,
            ..Default::default()
        }
    }

    /// Slice-8 record half: prologue on a snapshot clone, then
    /// the shared prepare; deltas diffed back to the snapshot.
    pub(super) fn prepare_generate(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        symbols: &SymbolTable,
    ) -> Result<PreparedGenerate, CompileError> {
        //  union: record-phase probes captured on this
        // (possibly worker) thread, transferred via the
        // prepared entry to `unit.parse_probes` at replay.
        let session = ash_resolve::resolve::ProbeSession::start();
        let result = self.prepare_generate_snapshot(source, unit, symbols);
        let probes = session.finish();
        let mut prepared = result?;
        prepared.probes = probes;
        Ok(prepared)
    }

    fn prepare_generate_snapshot(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        symbols: &SymbolTable,
    ) -> Result<PreparedGenerate, CompileError> {
        let mut work = unit.clone();
        let (program, code, debug_line_map) = self.generate_prologue(source, &mut work, symbols)?;
        let mut prepared = prepare_finish(source, &work, &program, &code, None)?;
        prepared.set_prologue_diff(unit, &work);
        prepared.set_debug_line_map(debug_line_map);
        Ok(prepared)
    }

    /// Slice-8 emit half: options from the filled unit + prepared.
    pub(super) fn emit_prepared_unit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &PreparedGenerate,
    ) -> Result<(), CompileError> {
        let opts = self.emit_options(prepared.debug_line_map().cloned());
        emit_prepared(source, unit, prepared, opts)
    }
}
