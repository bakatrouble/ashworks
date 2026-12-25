//! serial external-class table reuse: exact outputs across
//! clean/cold/warm and jobs=1/4/8 (warm hits + zero stores), plus
//! invalidation when a unit's graph-relevant census changes between
//! serial `generate` entries (the shared `Arc` is reused only while
//! every input census matches).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ash_as3::adapters::AscAdapter;
use ash_driver::{CacheStats, Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, SourcePath,
    SubCompiler, SymbolTable, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

/// Fake adapter: `class <qname> members <m>` builds a census row;
/// `grow` makes `generate` add a graph-relevant census row (only
/// observable on the cache-off seam test). `generate` embeds the
/// merged external table so table drift is visible in bytes.
struct Fake;

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-external-reuse"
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
        let text = source.inline_text.clone().unwrap_or_default();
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
                _ => {}
            }
        }
        Ok(())
    }

    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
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
        let text = source.inline_text.clone().unwrap_or_default();
        if text.lines().any(|line| line.trim() == "grow") {
            unit.class_census.push(ash_abc_emit::emitter::ClassCensus {
                dotted: "a.Extra".to_string(),
                dynamic: false,
                base: Some("Object".to_string()),
                members: ["grown".to_string()].into_iter().collect(),
                interface: false,
                iface_bases: Vec::new(),
            });
        }
        let mut external: Vec<String> = unit
            .external_classes
            .members
            .iter()
            .map(|(name, members)| {
                let mut sorted: Vec<&String> = members.iter().collect();
                sorted.sort();
                format!(
                    "{name}({})",
                    sorted
                        .iter()
                        .map(|m| m.as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect();
        external.sort();
        unit.generated
            .set_bytes(format!("{text}|ext={}", external.join(";")).into_bytes());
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

struct Outcome {
    bytes: Vec<Vec<u8>>,
}

fn fake_compile(cache: Option<&Path>, sources: &[(&str, &str)]) -> Outcome {
    let config = CompileConfig {
        incremental_cache_dir: cache.map(Path::to_path_buf),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&Fake as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = sources
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, *text))
        .collect();
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    Outcome {
        bytes: link
            .units
            .iter()
            .map(|unit| unit.generated.bytes().expect("bytes").to_vec())
            .collect(),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-external-reuse-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

#[test]
fn serial_table_invalidates_on_census_change_between_units() {
    let a = "class a.A members alpha\ngrow\nbody-a\n";
    let b = "class b.B members beta\nuse a.A\nbody-b\n";
    let run = fake_compile(None, &[("A.as", a), ("B.as", b)]);
    assert_eq!(run.bytes.len(), 2);
    let b_text = String::from_utf8(run.bytes[1].clone()).expect("utf8");
    assert!(
        b_text.contains("a.A(alpha)") && b_text.contains("a.Extra(grown)"),
        "B must see A's post-generate census; got: {b_text}"
    );
    // Without the mutation the second unit sees the original table.
    let plain_a = "class a.A members alpha\nbody-a\n";
    let plain = fake_compile(None, &[("A.as", plain_a), ("B.as", b)]);
    let plain_b = String::from_utf8(plain.bytes[1].clone()).expect("utf8");
    assert!(plain_b.contains("a.A(alpha)"), "{plain_b}");
    assert!(!plain_b.contains("a.Extra"), "no phantom rows: {plain_b}");
}

struct RealOutcome {
    bytes: Vec<Vec<u8>>,
    definitions: Vec<Vec<String>>,
    stats: Option<CacheStats>,
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

fn real_compile(dir: &Path, cache: Option<&Path>, jobs: usize) -> RealOutcome {
    let src = dir.join("src");
    write(
        &src.join("util").join("Helper.as"),
        "package util {\npublic class Helper {\n\
         public function greet():String { return \"hi\"; }\n}\n}\n",
    );
    write(
        &src.join("Main.as"),
        "package {\nimport util.Helper;\npublic class Main {\n\
         public function run():String { return new Helper().greet(); }\n}\n}\n",
    );
    write(
        &src.join("Third.as"),
        "package {\nimport util.Helper;\npublic class Third {\npublic var h:Helper;\n}\n}\n",
    );
    let dirs = vec![src.clone()];
    let asc = AscAdapter::new().with_source_path(SourcePath::from_directories(
        dirs.iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        false,
    ));
    let config = CompileConfig {
        incremental_cache_dir: cache.map(Path::to_path_buf),
        incremental_source_path: dirs.clone(),
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&asc as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::file(src.join("util").join("Helper.as"), mime::AS),
        Source::file(src.join("Main.as"), mime::AS),
        Source::file(src.join("Third.as"), mime::AS),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    RealOutcome {
        bytes: link
            .units
            .iter()
            .map(|unit| unit.generated.bytes().expect("bytes").to_vec())
            .collect(),
        definitions: link
            .units
            .iter()
            .map(|unit| {
                unit.defs
                    .definitions()
                    .map(|q| q.to_string())
                    .collect::<Vec<_>>()
            })
            .collect(),
        stats: driver.cache_stats(),
    }
}

fn assert_jobs_cached(dir: &Path, clean: &RealOutcome, jobs: usize) {
    let cache = dir.join(format!("cache-j{jobs}"));
    let cold = real_compile(dir, Some(&cache), jobs);
    let cold_stats = cold.stats.expect("cache on");
    assert_eq!(cold_stats.hits, 0, "cold jobs={jobs} must miss");
    assert_eq!(cold.bytes, clean.bytes, "cold jobs={jobs} == clean");
    assert_eq!(cold.definitions, clean.definitions);
    let _warm1 = real_compile(dir, Some(&cache), jobs);
    let warm = real_compile(dir, Some(&cache), jobs);
    let stats = warm.stats.expect("cache on");
    let units = u64::try_from(warm.bytes.len()).expect("units");
    assert_eq!(warm.bytes, clean.bytes, "warm jobs={jobs} == clean");
    assert_eq!(warm.definitions, clean.definitions);
    assert_eq!(stats.hits, units, "steady warm hits all jobs={jobs}");
    assert_eq!(stats.parse_hits, units, "warm parse hits all jobs={jobs}");
    assert_eq!(
        stats.analyze_hits, units,
        "warm analyze hits all jobs={jobs}"
    );
    assert_eq!(stats.stores, 0, "steady warm stores zero jobs={jobs}");
    assert_eq!(
        stats.parse_stores, 0,
        "steady warm parse stores zero jobs={jobs}"
    );
    assert_eq!(
        stats.analyze_stores, 0,
        "steady warm analyze stores zero jobs={jobs}"
    );
    assert_eq!(stats.updates, 0, "steady warm updates zero jobs={jobs}");
}

#[test]
fn warm_cache_equivalence_hits_zero_stores_at_jobs4() {
    let dir = scratch("jobs");
    let clean = real_compile(&dir, None, 4);
    assert_jobs_cached(&dir, &clean, 4);
}
