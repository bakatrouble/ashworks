//! Slice-4 parse-cache regressions: warm builds skip `parse1`/`parse2` for eligible adapters with identical
//! downstream state. The fake's parse stages record exactly the delta the parsed payload captures.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

use flex_compiler_core::{
    AscAdapter, CacheStats, CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver,
    MultiName, NoPreLink, NullBenchmark, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

#[derive(Default)]
struct Calls {
    parse1: Vec<String>,
    parse2: Vec<String>,
    generate: Vec<String>,
}

struct Fake {
    calls: Arc<Mutex<Calls>>,
}

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-parse-cache"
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
                    unit.defs.add_top_level(flex_ids::QName::parse_any(qname));
                    unit.class_census.push(abc::emitter::ClassCensus {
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
                ["def", qname] => unit.defs.add_top_level(flex_ids::QName::parse_any(qname)),
                ["use", qname] => unit.deps.add(flex_ids::QName::parse_any(qname)),
                ["inh", local] => unit.resolve_state.add_inheritance(MultiName::new(
                    vec![flex_ids::Symbol::intern("")],
                    flex_ids::Symbol::intern(local),
                )),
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
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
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
                stage: flex_compiler_core::Stage::Postprocess,
                source: source.name.clone(),
                message: "no bytes".to_string(),
                kind: flex_compiler_core::SubCompilerFailureKind::Other,
            });
        }
        Ok(())
    }
}

/// Everything downstream of parse must match across cold,
/// warm, and clean compiles.
#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    context: Vec<(String, String)>,
    census: Vec<String>,
    resolve_summary: String,
}

struct Outcome {
    projections: Vec<Projection>,
    calls: Calls,
    stats: Option<CacheStats>,
}

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-parse-{name}-{}-{n}", std::process::id()));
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
    let mut census: Vec<String> = unit
        .class_census
        .iter()
        .map(|row| format!("{}:{}", row.dotted, row.members.len()))
        .collect();
    census.sort();
    let rs = &unit.resolve_state;
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
        context,
        census,
        resolve_summary: format!(
            "inh={} e={} h={}",
            rs.inheritance.len(),
            rs.expressions.len(),
            rs.inheritance_history.len()
        ),
    }
}

fn run_compile(cache: Option<&Path>, options: &str, sources: &[(&str, &str)]) -> Outcome {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let fake = Fake {
        calls: Arc::clone(&calls),
    };
    let config = CompileConfig {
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
    let projections: Vec<Projection> = link.units.iter().map(project).collect();
    let taken = std::mem::take(&mut *calls.lock().unwrap());
    Outcome {
        projections,
        calls: taken,
        stats: driver.cache_stats(),
    }
}

const HELPER: &str = "class util.Helper members greet\nbody-helper\n";
const HELPER_BODY2: &str = "class util.Helper members greet\nbody-helper-v2\n";
const MAIN: &str = "def app.Main\nuse util.Helper\ninh util.Helper\nbody-main\n";

fn two<'a>(main: &'a str, helper: &'a str) -> [(&'a str, &'a str); 2] {
    [("Helper.as", helper), ("Main.as", main)]
}

#[test]
fn warm_skips_parse_and_matches_clean() {
    let dir = scratch("warm");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert_eq!(cold.calls.parse1.len(), 2, "cold parses both units");
    assert_eq!(cold.calls.parse2.len(), 2);
    assert_eq!(cold.calls.generate.len(), 2);
    let stats = cold.stats.expect("cache on");
    assert_eq!(stats.parse_stores, 2, "both units persisted parsed");

    let warm = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert!(
        warm.calls.parse1.is_empty(),
        "warm skips parse1: {:?}",
        warm.calls.parse1
    );
    assert!(warm.calls.parse2.is_empty(), "warm skips parse2");
    assert!(warm.calls.generate.is_empty(), "warm skips generate");
    assert_eq!(
        warm.projections, cold.projections,
        "restored projections == cold (incl. resolve promotions)"
    );
    assert_eq!(warm.stats.expect("cache on").parse_hits, 2);

    let clean = run_compile(None, "", &two(MAIN, HELPER));
    assert_eq!(
        warm.projections, clean.projections,
        "warm == clean-cache-off projections"
    );
}

#[test]
fn source_edit_reparses_only_the_edited_unit() {
    let dir = scratch("edit");
    let cache = dir.join("cache");
    let _cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    let edited = run_compile(Some(&cache), "", &two(MAIN, HELPER_BODY2));
    assert_eq!(
        edited.calls.parse1,
        vec!["Helper.as".to_string()],
        "body edit re-parses only the edited unit"
    );
    assert_eq!(edited.calls.parse2, vec!["Helper.as".to_string()]);
    assert_eq!(
        edited.calls.generate,
        vec!["Helper.as".to_string()],
        "stable signature: dependent generate still hits"
    );
    let clean = run_compile(None, "", &two(MAIN, HELPER_BODY2));
    assert_eq!(edited.projections, clean.projections, "cached == clean");
}

#[test]
fn define_flip_reparses() {
    // Options are in the parse key: flipping the define string
    // must miss the parsed entry even with sources unchanged.
    let dir = scratch("define");
    let cache = dir.join("cache");
    let sources = two(MAIN, HELPER);
    let cold = run_compile(Some(&cache), "defines=v1", &sources);
    assert_eq!(cold.calls.parse1.len(), 2);
    let warm = run_compile(Some(&cache), "defines=v1", &sources);
    assert!(warm.calls.parse1.is_empty(), "same defines hit");
    let flipped = run_compile(Some(&cache), "defines=v2", &sources);
    assert_eq!(flipped.calls.parse1.len(), 2, "define flip re-parses");
    let clean = run_compile(None, "defines=v2", &sources);
    assert_eq!(flipped.projections, clean.projections, "cached == clean");
}

#[test]
fn corrupt_parsed_entry_reparses_and_heals() {
    let dir = scratch("corrupt");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    let parsed_dir = cache.join("parsed");
    for entry in std::fs::read_dir(&parsed_dir)
        .expect("parsed dir")
        .flatten()
    {
        std::fs::write(entry.path(), b"garbage").expect("corrupt entry");
    }
    let recovered = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert_eq!(recovered.calls.parse1.len(), 2, "corrupt entries re-parse");
    assert_eq!(recovered.projections, cold.projections, "recovered == cold");
    let warm = run_compile(Some(&cache), "", &two(MAIN, HELPER));
    assert!(warm.calls.parse1.is_empty(), "rewritten entries heal");
    assert_eq!(warm.projections, cold.projections);
}

#[test]
fn timing_note_real_asc_parse_share() {
    // Printed, not asserted: cold (parse+analyze+generate) vs
    // warm (analyze+generate only) wall time on a synthetic
    // many-unit project through the real AscAdapter.
    let dir = scratch("timing");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    let mut roots: Vec<PathBuf> = Vec::new();
    for i in 0..48 {
        let methods: Vec<String> = (0..40)
            .map(|m| format!("public function m{m}():String {{ return \"v{i}-{m}\"; }}"))
            .collect();
        let text = format!(
            "package gen {{\npublic class C{i} {{\n{}\n}}\n}}\n",
            methods.join("\n")
        );
        let file = src.join(format!("C{i}.as"));
        std::fs::write(&file, text).expect("write unit");
        roots.push(file);
    }
    let run = |cache: Option<&Path>| {
        let asc = AscAdapter::new().with_source_path(SourcePath::from_directories(
            vec![src.to_string_lossy().into_owned()],
            false,
        ));
        let config = CompileConfig {
            incremental_cache_dir: cache.map(Path::to_path_buf),
            ..CompileConfig::default()
        };
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(config, vec![&asc as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let sources: Vec<Source> = roots
            .iter()
            .cloned()
            .map(|f| Source::file(f, mime::AS))
            .collect();
        let start = std::time::Instant::now();
        let link = driver
            .compile(sources, &mut symbols, &mut pre)
            .expect("compile");
        let elapsed = start.elapsed();
        let bytes: Vec<Vec<u8>> = link
            .units
            .iter()
            .map(|u| u.generated.bytes().expect("bytes").to_vec())
            .collect();
        (elapsed, bytes, driver.cache_stats())
    };
    let cache = dir.join("cache");
    let (cold_t, cold_bytes, cold_stats) = run(Some(&cache));
    let (warm_t, warm_bytes, warm_stats) = run(Some(&cache));
    assert_eq!(warm_bytes, cold_bytes, "warm ABC == cold ABC");
    assert_eq!(warm_stats.expect("cache on").parse_hits, 48);
    assert_eq!(cold_stats.expect("cache on").parse_stores, 48);
    // Parse-only share: drop the generate entries so this run
    // skips parse1+parse2 but still generates live.
    std::fs::remove_dir_all(cache.join("entries")).expect("drop generate entries");
    let (parse_only_t, parse_only_bytes, parse_only_stats) = run(Some(&cache));
    assert_eq!(parse_only_bytes, cold_bytes);
    assert_eq!(parse_only_stats.expect("cache on").parse_hits, 48);
    // Analyze share (slice 5): drop analyzed entries so this run
    // skips parse+generate but analyzes live.
    for entry in std::fs::read_dir(cache.join("analyzed"))
        .expect("analyzed")
        .flatten()
    {
        std::fs::remove_file(entry.path()).expect("drop analyzed entry");
    }
    let (az_t, az_bytes, az_stats) = run(Some(&cache));
    assert_eq!(az_bytes, cold_bytes);
    let az_stats = az_stats.expect("cache on");
    assert_eq!(az_stats.parse_hits, 48);
    assert_eq!(az_stats.analyze_hits, 0);
    eprintln!(
        "parse-cache timing (48 ASC units): cold {cold_t:?} warm-all {warm_t:?} saved {:.1}% \
         (parse+analyze+generate); parse+analyze {parse_only_t:?} saved {:.1}% (generate live); \
         analyze-live {az_t:?} saved {:.1}% (analyze share ≈ {:.1}%)",
        100.0 * (1.0 - warm_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (1.0 - parse_only_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (1.0 - az_t.as_secs_f64() / cold_t.as_secs_f64()),
        100.0 * (az_t.as_secs_f64() - warm_t.as_secs_f64()) / cold_t.as_secs_f64()
    );
}
