//! FLEX-74 residue driver behaviors (public API only):
//! PreLink loop cap, `markDone` bytecode gate, `getExtraSources`
//! visited bit, and SymbolTable-backed bundle registration/resolution.

use std::sync::Arc;
use std::sync::Mutex;

use std::collections::HashSet;

use flex_compiler_core::prelink::tickets::graph::{Catalog, build_graph};
use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerContext, CompilerSlot, Driver,
    GeneratedKind, MAX_PRELINK_ROUNDS, NoPreLink, NullBenchmark, PreLink, Source, Stage,
    SubCompiler, SymbolTable, UnitResolveState, Workflow, mime,
};

/// Sub-compiler whose `generate` optionally leaves bytecode
/// (`CompilationUnit::bytes`, the port's `isBytecodeAvailable`).
struct GenFakeCompiler {
    emit_bytes: bool,
}

impl SubCompiler for GenFakeCompiler {
    fn name(&self) -> &'static str {
        "gen-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.add_definition(unit.source_name.clone());
        Ok(())
    }
    fn parse2(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _: &Source,
        _: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        if self.emit_bytes {
            unit.bytes = Some(vec![0xAB]);
        }
        Ok(())
    }
    fn postprocess(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
}

fn compile_one(fake: &dyn SubCompiler) -> flex_compiler_core::LinkInput {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    driver
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols,
            &mut pre,
        )
        .expect("compile")
}

/// `markDone` gate (`CompilerAPI.java:4406-4421`): only units whose
/// source `isCompiled()` (`Source.java:301-304`, bytecode available)
/// reach `Done`; a generate that produces no bytecode leaves the
/// unit un-done (Java `unitsReset` would reset it next batch).
#[test]
fn mark_done_requires_bytecode() {
    let no_bytes = GenFakeCompiler { emit_bytes: false };
    let link = compile_one(&no_bytes);
    let unit = &link.units[0];
    assert!(unit.workflow.has(Stage::Generate));
    assert!(!unit.workflow.is_done(), "no bytecode -> not Done");

    let bytes = GenFakeCompiler { emit_bytes: true };
    let link = compile_one(&bytes);
    assert!(link.units[0].workflow.is_done(), "bytecode -> Done");
}

/// PreLink that reports "more sources" for a fixed number of rounds.
struct CountingPreLink {
    runs: Arc<Mutex<usize>>,
    posts: Arc<Mutex<usize>>,
    true_rounds: usize,
}

impl PreLink for CountingPreLink {
    fn run(&mut self, _: &mut Vec<Source>, _: &mut Vec<CompilationUnit>) -> bool {
        let n = *self.runs.lock().unwrap() + 1;
        *self.runs.lock().unwrap() = n;
        n <= self.true_rounds
    }
    fn post_run(&mut self, _: &mut Vec<CompilationUnit>) {
        *self.posts.lock().unwrap() += 1;
    }
}

fn compile_with_prelink(pre: &mut CountingPreLink) {
    let fake = GenFakeCompiler { emit_bytes: true };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    driver
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols,
            pre,
        )
        .expect("compile");
}

/// PreLink loop cap (`CompilerAPI.java:1591: count++ < 1000`): rounds
/// beyond the port's former 8-round spike cap now run to fixpoint,
/// and an always-more PreLink still terminates at the cap.
#[test]
fn prelink_loop_runs_past_spike_cap_and_stops_at_java_cap() {
    let runs = Arc::new(Mutex::new(0_usize));
    let posts = Arc::new(Mutex::new(0_usize));
    let mut pre = CountingPreLink {
        runs: runs.clone(),
        posts: posts.clone(),
        true_rounds: 20,
    };
    compile_with_prelink(&mut pre);
    assert_eq!(*runs.lock().unwrap(), 21, "20 more-rounds + final round");
    assert_eq!(*posts.lock().unwrap(), 1);

    let runs = Arc::new(Mutex::new(0_usize));
    let posts = Arc::new(Mutex::new(0_usize));
    let mut pre = CountingPreLink {
        runs: runs.clone(),
        posts: posts.clone(),
        true_rounds: usize::MAX,
    };
    compile_with_prelink(&mut pre);
    assert_eq!(*runs.lock().unwrap(), MAX_PRELINK_ROUNDS);
    assert_eq!(MAX_PRELINK_ROUNDS, 1000);
    assert_eq!(*posts.lock().unwrap(), 1);
}

/// Frame/bundle fake: records `[Frame]` classes and bundle history
/// at parse1 the way the ASC/I18n adapters do; `.properties` units
/// define a marker top-level definition and name their own bundle.
struct FrameFakeCompiler;

impl SubCompiler for FrameFakeCompiler {
    fn name(&self) -> &'static str {
        "frame-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        matches!(mime, mime::AS | mime::PROPERTIES)
    }
    fn preprocess(&self, _: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        if unit.source_name.ends_with(".properties") {
            let marker = if unit.source_name.starts_with("a/") {
                "DEFA"
            } else {
                "DEFB"
            };
            unit.add_definition(marker.to_string());
            unit.add_resource_bundle("Bar".to_string());
        } else if unit.source_name == "Main.as" {
            unit.add_definition("Main".to_string());
            unit.context.set("frame.loader_class", "a.foo.Loader");
            unit.add_extra_class("a.foo.Extra".to_string());
            for name in ["a.foo.Bar", "Bar", "zzz.Bar", "Missing.Thing"] {
                unit.add_resource_bundle(name.to_string());
            }
        } else if unit.source_name.ends_with("Extra.as") {
            unit.add_definition("a.foo.Extra".to_string());
        } else if unit.source_name.ends_with("Loader.as") {
            unit.add_definition("a.foo.Loader".to_string());
        }
        Ok(())
    }
    fn parse2(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _: &Source,
        _: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.bytes = Some(vec![0xAB]);
        Ok(())
    }
    fn postprocess(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
}

/// `getExtraSources` + `checkResourceBundles` through the
/// `SymbolTable` bundle registry (`CompilerAPI.java:3962-4004`
/// registration, `:4370-4393` resolution): same-stem bundles in
/// different packages resolve by qualified name, unqualified names
/// take the first provider, namespace mismatches and unknown names
/// resolve to nothing, and every unit carries the `extraSources`
/// visit bit afterwards.
#[test]
fn extra_sources_registers_bundles_and_marks_units() {
    let fake = FrameFakeCompiler;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::inline("Main.as", mime::AS, "package {}"),
        Source::new("a/foo/Bar.properties", mime::PROPERTIES, "test", 1),
        Source::new("b/foo/Bar.properties", mime::PROPERTIES, "test", 2),
        Source::inline("a/foo/Extra.as", mime::AS, "package a.foo {}"),
        Source::inline("a/foo/Loader.as", mime::AS, "package a.foo {}"),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");

    assert_eq!(
        symbols.find_source_by_resource_bundle_name("a.foo.Bar"),
        Some("a/foo/Bar.properties")
    );
    assert_eq!(
        symbols.find_source_by_resource_bundle_name("zzz.Bar"),
        None,
        "namespace mismatch must not register"
    );
    let main = link
        .units
        .iter()
        .find(|u| u.source_name == "Main.as")
        .expect("main unit");
    assert_eq!(main.resource_bundles, vec!["DEFA".to_string()]);
    let bundle_a = link
        .units
        .iter()
        .find(|u| u.source_name == "a/foo/Bar.properties")
        .expect("bundle a unit");
    assert!(
        bundle_a.resource_bundles.is_empty(),
        "bundle unit carries no self edge: {bundle_a:?}"
    );
    assert!(
        link.units.iter().all(|u| u.workflow.has_extra_sources()),
        "getExtraSources visited every unit"
    );
}

fn sim_unit(name: &str, defined: &[&str], deps: &[(&str, &str)]) -> CompilationUnit {
    let mut unit = CompilationUnit {
        source_name: name.into(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: defined.iter().map(|d| (*d).to_string()).collect(),
        defined_classes: Vec::new(),
        referenced_names: HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diagnostics: Vec::new(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        parse_probes: Vec::new(),
        generated_kind: GeneratedKind::None,
        file_private_ticket: None,
        file_includes: Vec::new(),
        resolve_state: UnitResolveState::default(),
    };
    for (dep, kinds) in deps {
        unit.add_dependency_kinded((*dep).to_string(), kinds);
    }
    unit
}

fn empty_catalog() -> Catalog {
    Catalog::from_scripts(Vec::new(), Vec::new(), HashSet::new(), HashSet::new())
}

/// Ticket budget divisor is the threaded `factor`
/// (`CompilerAPI.java:1050-1062`): 150 units at stand-in size
/// 1000 mint first-source ticket 100 at factor 1000, 149 at 10.
#[test]
fn ticket_budget_uses_threaded_factor() {
    let run = |factor: u32| -> Option<u32> {
        let units: Vec<CompilationUnit> = (0..150)
            .map(|i| {
                let name = format!("U{i}.as");
                let def = format!("U{i}");
                sim_unit(&name, &[&def], &[])
            })
            .collect();
        let names: Vec<String> = units.iter().map(|u| u.source_name.clone()).collect();
        let mut graph = build_graph(
            &units,
            &empty_catalog(),
            &names,
            factor,
            &[],
            &HashSet::new(),
        );
        for &root in &graph.roots {
            graph.sim.append(root);
        }
        graph.sim.batch2();
        let first = graph.app_node_of_unit[0].expect("first node");
        graph.sim.nodes[first].ticket
    };
    assert_eq!(run(1000), Some(100), "factor 1000 admits 100 per wave");
    assert_eq!(run(10), Some(149), "factor 10 admits one per wave");
}

/// Deferred divergence pin (`CompilerAPI.java:1130,1183,1233`):
/// Java fails readiness on unresolved deps, but simulation
/// unresolved edges include catalog-resolution gaps and failing
/// them stalls validated scenarios (probe recorded in
/// `docs/workflow/driver-f74-residue.md` §6). Until the resolver
/// gap closes, a host with an unresolved inheritance dep still
/// mints its ticket.
#[test]
fn ticket_sim_unresolved_dep_still_mints() {
    let units = vec![sim_unit(
        "Main.as",
        &["Main"],
        &[("Missing", "i"), ("AlsoMissing", "s")],
    )];
    let mut graph = build_graph(
        &units,
        &empty_catalog(),
        &["Main.as".into()],
        1000,
        &[],
        &HashSet::new(),
    );
    for &root in &graph.roots {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    let host = graph.app_node_of_unit[0].expect("host node");
    assert_eq!(graph.sim.nodes[host].ticket, Some(0));
}
