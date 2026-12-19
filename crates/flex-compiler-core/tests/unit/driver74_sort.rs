//! FLEX-74 residue slice 6: `sortInheritance`
//! (`CompilerAPI.java:289,3413-3450` over
//! `util/graph/Algorithms.java:48-90`) in batch1 — Kahn order,
//! lockstep reorder, cycle diagnostics.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver, NoPreLink, NullBenchmark,
    Source, Stage, SubCompiler, SymbolTable, mime,
};

/// Fake compiler: parse1 records the configured definition +
/// kind-`i` deps per source; every phase logs `{stage}:{source}`.
struct SortFake {
    log: Arc<Mutex<Vec<String>>>,
    defs: HashMap<String, String>,
    parents: HashMap<String, Vec<String>>,
}

impl SortFake {
    fn record(&self, stage: Stage, source: &Source) {
        self.log
            .lock()
            .unwrap()
            .push(format!("{stage:?}:{}", source.name));
    }
}

impl SubCompiler for SortFake {
    fn name(&self) -> &'static str {
        "sort-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        self.record(Stage::Preprocess, source);
        Ok(())
    }
    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.record(Stage::Parse1, source);
        if let Some(def) = self.defs.get(&source.name) {
            unit.defs
                .add_top_level(flex_ids::QName::parse_any(&(def.clone())));
        }
        if let Some(parents) = self.parents.get(&source.name) {
            for parent in parents {
                unit.deps.add_kinded(
                    flex_ids::QName::parse_any(&(parent.clone())),
                    flex_ids::DepKinds::from_codes("i"),
                );
            }
        }
        Ok(())
    }
    fn parse2(&self, source: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        self.record(Stage::Parse2, source);
        Ok(())
    }
    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = [
            Stage::Analyze1,
            Stage::Analyze2,
            Stage::Analyze3,
            Stage::Analyze4,
        ][(pass.max(1) - 1) as usize];
        self.record(stage, source);
        Ok(())
    }
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.record(Stage::Generate, source);
        unit.generated.set_bytes(vec![0xAB]);
        Ok(())
    }
    fn postprocess(&self, source: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        self.record(Stage::Postprocess, source);
        Ok(())
    }
}

fn compile(
    conservative: bool,
    defs: &[(&str, &str)],
    parents: &[(&str, &[&str])],
    order: &[&str],
) -> (
    Result<flex_compiler_core::LinkInput, CompileError>,
    Vec<String>,
    Vec<CompileError>,
) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let fake = SortFake {
        log: log.clone(),
        defs: defs
            .iter()
            .map(|(s, d)| ((*s).to_string(), (*d).to_string()))
            .collect(),
        parents: parents
            .iter()
            .map(|(s, ps)| {
                (
                    (*s).to_string(),
                    ps.iter().map(|p| (*p).to_string()).collect(),
                )
            })
            .collect(),
    };
    let config = CompileConfig {
        conservative,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = order
        .iter()
        .map(|name| Source::inline(*name, mime::AS, "package {}"))
        .collect();
    let result = driver.compile(roots, &mut symbols, &mut pre);
    let errors = driver.errors.clone();
    (result, log.lock().unwrap().clone(), errors)
}

fn stage_order(log: &[String], stage: &str) -> Vec<String> {
    log.iter()
        .filter(|e| e.starts_with(&format!("{stage}:")))
        .cloned()
        .collect()
}

/// Diamond (Java Kahn over `Algorithms.java:48-90`): sources
/// [Derived, Left, Right, Base] with Derived→Left,Right and
/// Left,Right→Base sort to [Base, Left, Right, Derived]
/// (initial degree-0 queue by id, FIFO, successors in
/// edge-addition order), visible in the Parse2 sweep order.
#[test]
fn sort_inheritance_diamond_order() {
    let (result, log, _) = compile(
        true,
        &[
            ("Derived.as", "Derived"),
            ("Left.as", "Left"),
            ("Right.as", "Right"),
            ("Base.as", "Base"),
        ],
        &[
            ("Derived.as", &["Left", "Right"][..]),
            ("Left.as", &["Base"][..]),
            ("Right.as", &["Base"][..]),
        ],
        &["Derived.as", "Left.as", "Right.as", "Base.as"],
    );
    let link = result.expect("compile");
    assert_eq!(
        stage_order(&log, "Parse2"),
        vec![
            "Parse2:Base.as",
            "Parse2:Left.as",
            "Parse2:Right.as",
            "Parse2:Derived.as"
        ],
        "topo order: {log:?}"
    );
    // Lockstep: LinkInput units follow the same reorder.
    let names: Vec<&str> = link.units.iter().map(|u| u.source_name.as_str()).collect();
    assert_eq!(names, vec!["Base.as", "Left.as", "Right.as", "Derived.as"]);
}

/// Reversed chain [Leaf, Mid, Root] sorts to [Root, Mid, Leaf].
#[test]
fn sort_inheritance_reversed_chain() {
    let (result, log, _) = compile(
        true,
        &[("Leaf.as", "Leaf"), ("Mid.as", "Mid"), ("Root.as", "Root")],
        &[("Leaf.as", &["Mid"][..]), ("Mid.as", &["Root"][..])],
        &["Leaf.as", "Mid.as", "Root.as"],
    );
    result.expect("compile");
    assert_eq!(
        stage_order(&log, "Parse2"),
        vec!["Parse2:Root.as", "Parse2:Mid.as", "Parse2:Leaf.as"]
    );
}

/// Already-ordered input is stable under the algorithm (pinned):
/// [Root, Mid, Leaf] stays [Root, Mid, Leaf].
#[test]
fn sort_inheritance_stable_when_already_ordered() {
    let (result, log, _) = compile(
        true,
        &[("Root.as", "Root"), ("Mid.as", "Mid"), ("Leaf.as", "Leaf")],
        &[("Mid.as", &["Root"][..]), ("Leaf.as", &["Mid"][..])],
        &["Root.as", "Mid.as", "Leaf.as"],
    );
    result.expect("compile");
    assert_eq!(
        stage_order(&log, "Parse2"),
        vec!["Parse2:Root.as", "Parse2:Mid.as", "Parse2:Leaf.as"]
    );
}

/// Cycle: no degree-0 vertex exists, each missing unit records
/// one `CircularInheritance` diagnostic, batch1 breaks before
/// Parse2 (Java `:289` false break), and the returned error is
/// the first missing unit's. Batch2 (no sort stage in Java)
/// compiles the same cycle untouched.
#[test]
fn sort_inheritance_cycle_breaks_with_diagnostics() {
    let (result, log, errors) = compile(
        true,
        &[("A.as", "A"), ("B.as", "B")],
        &[("A.as", &["B"][..]), ("B.as", &["A"][..])],
        &["A.as", "B.as"],
    );
    let err = result.expect_err("cycle must break batch1");
    let CompileError::ReportedDiagnostics { body, .. } = &err else {
        panic!("expected ReportedDiagnostics, got {err}");
    };
    assert!(body.contains("circular inheritance"), "{body:?}");
    assert_eq!(
        errors.len(),
        2,
        "one diagnostic per missing unit: {errors:?}"
    );
    assert!(errors[0].to_string().contains("A.as"));
    assert!(errors[1].to_string().contains("B.as"));
    assert!(
        !log.iter().any(|e| e.starts_with("Parse2:")),
        "break before parse2: {log:?}"
    );

    // batch2 has no sortInheritance call site in Java — same cycle
    // compiles (stages run; only batch1 sorts).
    let (result2, _, _) = compile(
        false,
        &[("A.as", "A"), ("B.as", "B")],
        &[("A.as", &["B"][..]), ("B.as", &["A"][..])],
        &["A.as", "B.as"],
    );
    assert!(result2.is_ok(), "batch2 must not sort: {result2:?}");
}
