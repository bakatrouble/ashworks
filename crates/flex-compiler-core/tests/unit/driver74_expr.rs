//! FLEX-74 slice 7: `resolveExpression` interleave alignment
//! (`CompilerAPI.java` batch1 `:330-340,:379`, batch2
//! `:508-518,:559,:577`). The fake records expression MultiNames
//! at analyze2/generate/postprocess transfer points and snapshots
//! kind-`e` dependency presence at later stages, pinning call
//! placement observably (promotion consumes the pending set, so
//! presence at a later stage proves a resolve ran in between).

use std::sync::Arc;
use std::sync::Mutex;

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver, MultiName, NoPreLink,
    NullBenchmark, Source, Stage, SubCompiler, SymbolTable, mime,
};

const TARGET: &str = "foo.Target";
const GEN_TARGET: &str = "foo.Gen";
const POST_TARGET: &str = "foo.Post";

fn multi(local: &str) -> MultiName {
    MultiName::new(
        vec![flex_ids::Symbol::intern("foo")],
        flex_ids::Symbol::intern(local),
    )
}

fn has_e_dep(unit: &CompilationUnit, qname: &str) -> bool {
    unit.deps
        .list
        .iter()
        .position(|dep| dep.name == flex_ids::QName::parse_any(qname))
        .is_some_and(|i| {
            unit.deps.list[i]
                .kind
                .contains(flex_ids::DepKinds::EXPRESSION)
        })
}

/// Fake compiler recording expression MultiNames per stage and
/// logging kind-`e` presence snapshots for `watch` QNames.
struct ExprFake {
    log: Arc<Mutex<Vec<String>>>,
    at_analyze2: Vec<MultiName>,
    at_generate: Vec<MultiName>,
    at_postprocess: Vec<MultiName>,
    watch: Vec<&'static str>,
}

impl ExprFake {
    fn snapshot(&self, stage: Stage, source: &Source, unit: &CompilationUnit) {
        for qname in &self.watch {
            self.log.lock().unwrap().push(format!(
                "{stage:?}:{}:{qname}:{}",
                source.name,
                has_e_dep(unit, qname)
            ));
        }
    }
}

impl Default for ExprFake {
    fn default() -> Self {
        ExprFake {
            log: Arc::new(Mutex::new(Vec::new())),
            at_analyze2: Vec::new(),
            at_generate: Vec::new(),
            at_postprocess: Vec::new(),
            watch: Vec::new(),
        }
    }
}

impl SubCompiler for ExprFake {
    fn name(&self) -> &'static str {
        "expr-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.defs.add_top_level(flex_ids::QName::parse_any(
            source.name.trim_end_matches(".as"),
        ));
        Ok(())
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        match pass {
            2 => {
                for name in &self.at_analyze2 {
                    unit.resolve_state.add_expression(name.clone());
                }
            }
            3 => self.snapshot(Stage::Analyze3, source, unit),
            _ => {}
        }
        Ok(())
    }
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.snapshot(Stage::Generate, source, unit);
        for name in &self.at_generate {
            unit.resolve_state.add_expression(name.clone());
        }
        unit.generated.set_bytes(vec![0xAB]);
        Ok(())
    }
    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        self.snapshot(Stage::Postprocess, source, unit);
        for name in &self.at_postprocess {
            unit.resolve_state.add_expression(name.clone());
        }
        Ok(())
    }
}

fn seeded_symbols() -> SymbolTable {
    let mut symbols = SymbolTable::default();
    symbols.define_str(TARGET, "foo/Target.as");
    symbols.define_str(GEN_TARGET, "foo/Gen.as");
    symbols.define_str(POST_TARGET, "foo/Post.as");
    symbols
}

fn compile(
    fake: &ExprFake,
    config: CompileConfig,
    roots: &[&str],
) -> (flex_compiler_core::LinkInput, Vec<String>) {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![fake], &mut bench);
    let mut symbols = seeded_symbols();
    let mut pre = NoPreLink;
    let sources: Vec<Source> = roots
        .iter()
        .map(|name| Source::inline(*name, mime::AS, "package {}"))
        .collect();
    let link = driver
        .compile(sources, &mut symbols, &mut pre)
        .expect("compile");
    (link, fake.log.lock().unwrap().clone())
}

fn watched(log: &[String], entry: &str) -> bool {
    log.iter().any(|e| e == entry)
}

/// Batch1 site 1 (`CompilerAPI.java:335-340`): with neither strict
/// nor warnings, the early resolve is skipped — the analyze2
/// expression is still pending at analyze3 — and the unconditional
/// post-postprocess resolve (`:379`) promotes it by link time.
#[test]
fn batch1_early_resolve_gated_off_without_strict_or_warnings() {
    let fake = ExprFake {
        at_analyze2: vec![multi("Target")],
        watch: vec![TARGET],
        ..ExprFake::default()
    };
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let (link, log) = compile(&fake, config, &["Main.as"]);
    assert!(
        watched(&log, "Analyze3:Main.as:foo.Target:false"),
        "site-1 resolve must be gated off: {log:?}"
    );
    assert!(has_e_dep(&link.units[0], TARGET), "site-2 resolve promotes");
}

/// Batch1 site 1 runs under the gate (`strict || warnings`,
/// `CompilerAPI.java:335-340`): the analyze2 expression is already
/// a kind-`e` dependency when analyze3 runs.
#[test]
fn batch1_early_resolve_runs_under_warnings_and_strict() {
    for config in [
        CompileConfig {
            conservative: true,
            warnings: true,
            ..CompileConfig::default()
        },
        CompileConfig {
            conservative: true,
            strict: true,
            ..CompileConfig::default()
        },
    ] {
        let fake = ExprFake {
            at_analyze2: vec![multi("Target")],
            watch: vec![TARGET],
            ..ExprFake::default()
        };
        let (link, log) = compile(&fake, config, &["Main.as"]);
        assert!(
            watched(&log, "Analyze3:Main.as:foo.Target:true"),
            "site-1 resolve must have run: {log:?}"
        );
        assert!(has_e_dep(&link.units[0], TARGET));
    }
}

/// Batch1 site 2 (`CompilerAPI.java:379`): an expression recorded
/// during postprocess promotes at the unconditional second
/// resolve (before the drain); an unresolvable one drops silently
/// (Java `iterator.remove()` on every entry, `:3768-3778`).
#[test]
fn batch1_second_resolve_promotes_postprocess_expressions() {
    let fake = ExprFake {
        at_postprocess: vec![multi("Post"), multi("Missing")],
        watch: vec![POST_TARGET],
        ..ExprFake::default()
    };
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let (link, log) = compile(&fake, config, &["Main.as"]);
    // Recorded during postprocess: not yet promoted at snapshot time.
    assert!(
        watched(&log, "Postprocess:Main.as:foo.Post:false"),
        "{log:?}"
    );
    let unit = &link.units[0];
    assert!(has_e_dep(unit, POST_TARGET), "site-2 resolve must promote");
    assert!(
        !unit
            .deps
            .list
            .iter()
            .any(|d| d.name == flex_ids::QName::parse_any("foo.Missing")),
        "unresolved MultiName drops at site 2"
    );
    assert!(unit.resolve_state.expressions.is_empty());
}

/// Batch2 arms (`CompilerAPI.java:559,:577`): the generate-recorded
/// expression is promoted before postprocess runs (generate-arm
/// resolve), and the postprocess-recorded one by link time
/// (postprocess-arm resolve). The analyze2 arm (`:513-518`,
/// unconditional in batch2) promotes the analyze2 expression
/// before generate.
#[test]
fn batch2_generate_and_postprocess_resolves_promote() {
    let fake = ExprFake {
        at_analyze2: vec![multi("Target")],
        at_generate: vec![multi("Gen")],
        at_postprocess: vec![multi("Post")],
        watch: vec![TARGET, GEN_TARGET],
        ..ExprFake::default()
    };
    let (link, log) = compile(&fake, CompileConfig::default(), &["Main.as"]);
    assert!(
        watched(&log, "Generate:Main.as:foo.Target:true"),
        "analyze2 arm must promote before generate: {log:?}"
    );
    assert!(
        watched(&log, "Postprocess:Main.as:foo.Gen:true"),
        "generate arm must promote before postprocess: {log:?}"
    );
    let unit = &link.units[0];
    assert!(has_e_dep(unit, TARGET));
    assert!(has_e_dep(unit, GEN_TARGET));
    assert!(has_e_dep(unit, POST_TARGET), "postprocess arm must promote");
}

/// Batch2 parallel convergence: with jobs=4 the generate/
/// postprocess resolves run on the grouped paths (caller-side
/// post-drain for generate, apply-loop for postprocess); final
/// dependency state matches the serial placement above.
#[test]
fn batch2_parallel_resolves_converge() {
    let fake = ExprFake {
        at_analyze2: vec![multi("Target")],
        at_generate: vec![multi("Gen")],
        at_postprocess: vec![multi("Post")],
        ..ExprFake::default()
    };
    let config = CompileConfig {
        jobs: 4,
        ..CompileConfig::default()
    };
    let (link, _) = compile(&fake, config, &["A.as", "B.as"]);
    assert_eq!(link.units.len(), 2);
    for unit in &link.units {
        assert!(
            has_e_dep(unit, TARGET),
            "{}: {:?}",
            unit.source_name,
            unit.deps.list.clone()
        );
        assert!(
            has_e_dep(unit, GEN_TARGET),
            "{}: {:?}",
            unit.source_name,
            unit.deps.list.clone()
        );
        assert!(
            has_e_dep(unit, POST_TARGET),
            "{}: {:?}",
            unit.source_name,
            unit.deps.list.clone()
        );
    }
}
