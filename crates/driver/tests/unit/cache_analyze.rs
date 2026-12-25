//! analyze-cache regressions: warm builds skip all four analyze passes with identical downstream state.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

use ash_driver::{CacheStats, Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, MultiName, NoPreLink, Source,
    SubCompiler, SymbolTable, mime,
};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
struct Calls {
    parse1: Vec<String>,
    parse2: Vec<String>,
    analyze: Vec<String>,
    generate: Vec<String>,
}

struct Fake {
    calls: Arc<Mutex<Calls>>,
}

fn multi(local: &str) -> MultiName {
    let empty = ash_ids::Symbol::empty();
    MultiName::new(vec![empty], ash_ids::Symbol::intern(local))
}

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-analyze-cache"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }

    fn parse_caching_eligible(&self) -> bool {
        true
    }

    fn analyze_caching_eligible(&self) -> bool {
        true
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
        self.calls.lock().unwrap().parse1.push(source.name.clone());
        let text = source.load_text().unwrap_or_default();
        for line in text.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            match fields.as_slice() {
                ["class", qname, "members", members] => {
                    unit.defs.add_top_level(ash_ids::QName::parse_any(qname));
                    unit.class_census.push(ash_abc_emit::emitter::ClassCensus {
                        dotted: (*qname).to_string(),
                        dynamic: false,
                        base: Some("Object".to_string()),
                        members: members
                            .split(',')
                            .filter(|m| !m.is_empty())
                            .map(ToString::to_string)
                            .collect::<HashSet<_>>(),
                        interface: false,
                        iface_bases: Vec::new(),
                    });
                }
                ["def", qname] => unit.defs.add_top_level(ash_ids::QName::parse_any(qname)),
                ["use", qname] => unit.deps.add(ash_ids::QName::parse_any(qname)),
                ["inh", local] => unit.resolve_state.add_inheritance(multi(local)),
                _ => {}
            }
        }
        unit.context.set("fake.parse1", "1");
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        self.calls.lock().unwrap().parse2.push(source.name.clone());
        unit.context.set("fake.parse2", "ok");
        Ok(())
    }

    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let mut calls = self.calls.lock().unwrap();
        calls.analyze.push(format!("{}:{pass}", source.name));
        let text = source.load_text().unwrap_or_default();
        match pass {
            1 => {
                let dep = if symbols.lookup_str("util.Helper").is_some() {
                    "saw.Helper"
                } else {
                    "miss.Helper"
                };
                let parsed = ash_ids::QName::parse_any(dep);
                unit.deps.add_kinded(parsed, ash_ids::DepKinds::EXPRESSION);
                for line in text.lines() {
                    if let Some(local) = line.strip_prefix("nsuse ") {
                        unit.resolve_state.add_namespace(multi(local.trim()));
                    }
                }
            }
            2 => {
                for line in text.lines() {
                    if let Some(local) = line.strip_prefix("typeuse ") {
                        unit.resolve_state.add_type(multi(local.trim()));
                    }
                }
                let rs = &mut unit.resolve_state;
                rs.add_import_package(ash_ids::Symbol::intern("util"));
                rs.add_import_package(ash_ids::Symbol::intern("nope"));
                rs.add_import_definition(ash_ids::QName::parse_any("util.Helper"));
                rs.add_import_definition(ash_ids::QName::parse_any("nope.Thing"));
                unit.diags.push_text("az-diag".to_string());
            }
            _ => {}
        }
        unit.context.set(
            format!("fake.analyze{pass}"),
            unit.defs.definitions().count().to_string(),
        );
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let mut calls = self.calls.lock().unwrap();
        calls.generate.push(source.name.clone());
        let text = source.load_text().unwrap_or_default();
        let n: Vec<String> = unit.deps.names().map(|q| q.to_string()).collect();
        unit.generated
            .set_bytes(format!("{text}|deps={}", n.join(",")).into_bytes());
        unit.generated.set_text("generated".to_string());
        Ok(())
    }
    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.generated.bytes().is_none() {
            return Err(CompileError::SubCompilerFailed {
                stage: ash_resolve::Stage::Postprocess,
                source: source.name.clone(),
                message: "no bytes".to_string(),
                kind: ash_resolve::SubCompilerFailureKind::Other,
                records: Vec::new(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    kinds: Vec<ash_ids::DepKinds>,
    diagnostics: Vec<String>,
    context: Vec<(String, String)>,
    census: usize,
    resolve_summary: String,
}

struct Outcome {
    projections: Vec<Projection>,
    calls: Calls,
    stats: Option<CacheStats>,
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-analyze-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn project(unit: &CompilationUnit) -> Projection {
    let mut context: Vec<(String, String)> = unit
        .context
        .attributes
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    context.sort();
    let rs = &unit.resolve_state;
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
        kinds: unit.deps.iter().map(|d| d.kind).collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
        context,
        census: unit.class_census.len(),
        resolve_summary: format!(
            "i{} n{} t{} e{} ih{} nh{} th{} eh{} ip{:?} id{:?}",
            rs.inheritance.len(),
            rs.namespaces.len(),
            rs.types.len(),
            rs.expressions.len(),
            rs.inheritance_history.len(),
            rs.namespace_history.len(),
            rs.type_history.len(),
            rs.expression_history.len(),
            rs.import_packages,
            rs.import_definitions
        ),
    }
}

fn run_compile(cache: Option<&Path>, options: &str, sources: &[(&str, &str)]) -> Outcome {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let fake = Fake {
        calls: Arc::clone(&calls),
    };
    let config = CompileConfig {
        strict: true,
        incremental_cache_dir: cache.map(Path::to_path_buf),
        incremental_options: options.to_string(),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&fake as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = sources
        .iter()
        .copied()
        .map(|(n, t)| Source::inline(n, mime::AS, t))
        .collect();
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    Outcome {
        projections: link.units.iter().map(project).collect(),
        calls: std::mem::take(&mut *calls.lock().unwrap()),
        stats: driver.cache_stats(),
    }
}

const HELPER: &str = "class util.Helper members greet\nbody-helper\n";
const HELPER_BODY2: &str = "class util.Helper members greet\nbody-helper-v2\n";
const HELPER_RENAMED: &str = "class util.Helper2 members greet\nbody-helper\n";
const MAIN: &str = "def app.Main\nuse util.Helper\ninh util.Helper\nnsuse util.Helper\ntypeuse util.Helper\nbody-main\n";

fn two<'a>(main: &'a str, helper: &'a str) -> [(&'a str, &'a str); 2] {
    [("Helper.as", helper), ("Main.as", main)]
}

#[test]
fn warm_skips_analyze_and_matches_clean() {
    let dir = scratch("warm");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert_eq!(cold.calls.analyze.len(), 8, "cold: 4 passes x 2 units");
    let cstats = cold.stats.expect("cache on");
    assert_eq!(cstats.parse_stores, 2);
    assert_eq!(cstats.analyze_stores, 2, "both units persisted analyzed");

    let warm = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert!(warm.calls.parse1.is_empty(), "warm skips parse1");
    assert!(
        warm.calls.analyze.is_empty(),
        "warm skips analyze: {:?}",
        warm.calls.analyze
    );
    assert!(warm.calls.generate.is_empty(), "warm skips generate");
    assert_eq!(warm.projections, cold.projections);
    let wstats = warm.stats.expect("cache on");
    assert_eq!(wstats.parse_hits, 2);
    assert_eq!(wstats.analyze_hits, 2);

    let clean = run_compile(None, "", &two(MAIN, HELPER));
    assert_eq!(warm.projections, clean.projections);
}

#[test]
fn interplay_parse_hit_analyze_miss_and_vice_versa() {
    let dir = scratch("interplay");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));

    // Analyze entries gone: parse still hits, analyze re-runs.
    for entry in std::fs::read_dir(cache.join("analyzed"))
        .expect("analyzed")
        .flatten()
    {
        std::fs::remove_file(entry.path()).expect("drop analyzed entry");
    }
    let az_miss = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert!(
        az_miss.calls.parse1.is_empty(),
        "parse still hits: {:?}",
        az_miss.calls.parse1
    );
    assert_eq!(az_miss.calls.analyze.len(), 8, "analyze re-runs live");
    assert!(az_miss.calls.generate.is_empty(), "generate still hits");
    assert_eq!(az_miss.projections, cold.projections);
    // Parsed entries gone: analyze still hits, parse re-runs.
    for entry in std::fs::read_dir(cache.join("parsed"))
        .expect("parsed")
        .flatten()
    {
        std::fs::remove_file(entry.path()).expect("drop parsed entry");
    }
    let parse_miss = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert_eq!(parse_miss.calls.parse1.len(), 2, "parse re-runs live");
    assert!(
        parse_miss.calls.analyze.is_empty(),
        "analyze still hits: {:?}",
        parse_miss.calls.analyze
    );
    assert_eq!(parse_miss.projections, cold.projections);
}

#[test]
fn sibling_and_define_edits_miss_analyze() {
    let dir = scratch("sibling");
    let cache = dir.join("cache");
    let _cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));

    // Body-only edit: Main's entry-symbols unchanged -> its analyze still hits; only Helper re-analyzes.
    let body = run_compile(Some(&cache), "", &two(MAIN, HELPER_BODY2));
    assert!(
        body.calls
            .analyze
            .iter()
            .all(|c| c.starts_with("Helper.as"))
    );
    assert_eq!(
        body.projections,
        run_compile(None, "", &two(MAIN, HELPER_BODY2)).projections
    );

    // Renaming the sibling definition changes Main's entry symbols (and its analyze1 saw/miss outcome): both miss.
    let renamed = run_compile(Some(&cache), "", &two(MAIN, HELPER_RENAMED));
    assert!(
        renamed
            .calls
            .analyze
            .iter()
            .any(|c| c.starts_with("Main.as"))
    );
    let clean_r = run_compile(None, "", &two(MAIN, HELPER_RENAMED));
    assert_eq!(renamed.projections, clean_r.projections);

    // Define flip (options in the analyze key) also misses.
    let v1 = run_compile(Some(&cache), "defines=v1", &two(MAIN, HELPER_RENAMED));
    assert_eq!(v1.calls.analyze.len(), 8);
    let warm = run_compile(Some(&cache), "defines=v1", &two(MAIN, HELPER_RENAMED));
    assert!(warm.calls.analyze.is_empty(), "same defines hit");
    let flipped = run_compile(Some(&cache), "defines=v2", &two(MAIN, HELPER_RENAMED));
    assert_eq!(flipped.calls.analyze.len(), 8, "define flip re-analyzes");
    assert_eq!(flipped.projections, v1.projections);
}

#[test]
fn corrupt_analyzed_entry_reanalyzes_and_heals() {
    let dir = scratch("corrupt");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    for entry in std::fs::read_dir(cache.join("analyzed"))
        .expect("analyzed")
        .flatten()
    {
        std::fs::write(entry.path(), b"garbage").expect("corrupt entry");
    }
    let recovered = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert_eq!(
        recovered.calls.analyze.len(),
        8,
        "corrupt entries re-analyze"
    );
    assert_eq!(recovered.projections, cold.projections, "recovered == cold");
    let warm = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert!(warm.calls.analyze.is_empty(), "rewritten entries heal");
}
