//! FLEX-74 residue driver behaviors (public API only):
//! PreLink loop cap, `markDone` bytecode gate, `getExtraSources`
//! visited bit, and SymbolTable-backed bundle registration/resolution.

use std::sync::Arc;
use std::sync::Mutex;

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver, MAX_PRELINK_ROUNDS,
    NoPreLink, NullBenchmark, PreLink, Source, Stage, SubCompiler, SymbolTable, mime,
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
        unit.defs
            .add_top_level(flex_ids::QName::parse_any(&(unit.source_name.clone())));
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
            unit.generated.set_bytes(vec![0xAB]);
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
            unit.defs.add_top_level(flex_ids::QName::parse_any(marker));
            unit.assets
                .add_resource_bundle(flex_ids::QName::from_parts("", "Bar"));
        } else if unit.source_name == "Main.as" {
            unit.defs.add_top_level(flex_ids::QName::parse_any("Main"));
            unit.context.set("frame.loader_class", "a.foo.Loader");
            unit.defs
                .add_extra_class(flex_ids::QName::parse_any("a.foo.Extra"));
            for name in ["a.foo.Bar", "Bar", "zzz.Bar", "Missing.Thing"] {
                unit.assets
                    .add_resource_bundle(flex_ids::QName::from_parts("", name));
            }
        } else if unit.source_name.ends_with("Extra.as") {
            unit.defs
                .add_top_level(flex_ids::QName::parse_any("a.foo.Extra"));
        } else if unit.source_name.ends_with("Loader.as") {
            unit.defs
                .add_top_level(flex_ids::QName::parse_any("a.foo.Loader"));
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
        unit.generated.set_bytes(vec![0xAB]);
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
        symbols.find_source_by_resource_bundle_name(flex_ids::Symbol::intern("a.foo.Bar")),
        Some(flex_ids::Symbol::intern("a/foo/Bar.properties"))
    );
    assert_eq!(
        symbols.find_source_by_resource_bundle_name(flex_ids::Symbol::intern("zzz.Bar")),
        None,
        "namespace mismatch must not register"
    );
    let main = link
        .units
        .iter()
        .find(|u| u.source_name == "Main.as")
        .expect("main unit");
    assert_eq!(
        main.assets
            .resource_bundles
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        vec!["DEFA".to_string()]
    );
    let bundle_a = link
        .units
        .iter()
        .find(|u| u.source_name == "a/foo/Bar.properties")
        .expect("bundle a unit");
    assert!(
        bundle_a.assets.resource_bundles.is_empty(),
        "bundle unit carries no self edge: {bundle_a:?}"
    );
    assert!(
        link.units.iter().all(|u| u.workflow.has_extra_sources()),
        "getExtraSources visited every unit"
    );
}
