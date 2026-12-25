//! Persistent per-unit cache tests: a fake sub-compiler
//! whose `generate` output depends on the unit's own text and on the
//! cross-unit external-class table the driver fills before
//! `generate`. Asserts warm-cache skipping, stable-signature
//! single-unit invalidation, dependent invalidation on API change,
//! corrupt-entry fallback, and byte equality with clean compiles.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

use ash_driver::{CacheStats, Driver, NullBenchmark};
use ash_mxml::r#gen::{ComponentInfo, PropertyInfo};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, SubCompiler,
    SymbolTable, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

/// Synthetic source grammar for the fake compiler:
/// `class <qname> members a,b` declares a definition + census row,
/// `def <qname>` a bare definition, `use <qname>` a dependency,
/// `useview <qname>` registers a merged component view whose `label`
/// property type comes from the test-controlled `view_type` (the
/// stand-in for a SWC/manifest harvest: it can change without the
/// source, symbols, or external classes changing); all other lines
/// are body text only `generate` sees.
struct Fake {
    log: Arc<Mutex<Vec<String>>>,
    view_type: Arc<Mutex<String>>,
}

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-cache"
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
                ["useview", qname] => {
                    let mut info = ComponentInfo::default();
                    let property = PropertyInfo {
                        type_name: Some(self.view_type.lock().unwrap().clone()),
                        writable: true,
                        ..PropertyInfo::default()
                    };
                    info.properties.insert("label".to_string(), property);
                    info.default_property = Some("label".to_string());
                    unit.mxml_components
                        .push((ash_ids::QName::parse_any(qname), info));
                }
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
        self.log.lock().unwrap().push(source.name.clone());
        let text = source.inline_text.clone().unwrap_or_default();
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
        let mut views: Vec<String> = unit
            .mxml_components
            .iter()
            .map(|(qname, info)| {
                let label_type = info
                    .properties
                    .get("label")
                    .and_then(|property| property.type_name.as_deref())
                    .unwrap_or("");
                format!("{qname}.label:{label_type}")
            })
            .collect();
        views.sort();
        unit.generated.set_bytes(
            format!("{text}|ext={}|view={}", external.join(";"), views.join(";")).into_bytes(),
        );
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

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-cache-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

struct Outcome {
    bytes: Vec<Vec<u8>>,
    generate_calls: Vec<String>,
    stats: Option<CacheStats>,
}

/// Compile `sources` ((name, text) pairs) with a fresh driver.
/// `cache_dir = None` is the clean (pre-cache) pipeline.
fn run_compile(cache_dir: Option<&Path>, options: &str, sources: &[(&str, &str)]) -> Outcome {
    run_compile_view(cache_dir, options, sources, "String")
}

/// [`run_compile`] with the harvested component-view property type.
fn run_compile_view(
    cache_dir: Option<&Path>,
    options: &str,
    sources: &[(&str, &str)],
    view_type: &str,
) -> Outcome {
    let log = Arc::new(Mutex::new(Vec::new()));
    let fake = Fake {
        log: Arc::clone(&log),
        view_type: Arc::new(Mutex::new(view_type.to_string())),
    };
    let config = CompileConfig {
        incremental_cache_dir: cache_dir.map(Path::to_path_buf),
        incremental_options: options.to_string(),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&fake as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = sources
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, *text))
        .collect();
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let bytes = link
        .units
        .iter()
        .map(|unit| unit.generated.bytes().expect("generated bytes").to_vec())
        .collect();
    let stats = driver.cache_stats();
    Outcome {
        bytes,
        generate_calls: log.lock().unwrap().clone(),
        stats,
    }
}

const HELPER_V1: &str = "class util.Helper members greet\nbody-helper-v1\n";
const HELPER_BODY_V2: &str = "class util.Helper members greet\nbody-helper-v2\n";
const HELPER_API_V2: &str = "class util.Helper members greet,wave\nbody-helper-v1\n";
const MAIN: &str = "def app.Main\nuse util.Helper\nbody-main\n";

fn two_sources(helper: &str) -> [(&str, &str); 2] {
    [("Helper.as", helper), ("Main.as", MAIN)]
}

#[test]
fn warm_cache_skips_generate_and_matches_clean() {
    let dir = scratch("warm");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    assert_eq!(
        cold.generate_calls.len(),
        2,
        "cold run generates everything"
    );
    assert_eq!(cold.stats.expect("cache on").stores, 2);
    assert!(
        cache.join("entries").is_dir(),
        "entries written under cache dir"
    );

    let warm = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    assert!(
        warm.generate_calls.is_empty(),
        "warm run must skip generate, ran: {:?}",
        warm.generate_calls
    );
    assert_eq!(warm.bytes, cold.bytes, "warm output == cold output");
    assert_eq!(warm.stats.expect("cache on").hits, 2);

    let clean = run_compile(None, "", &two_sources(HELPER_V1));
    assert_eq!(clean.generate_calls.len(), 2);
    assert_eq!(clean.bytes, cold.bytes, "cached output == clean output");
}

#[test]
fn body_edit_regenerates_only_the_edited_unit() {
    let dir = scratch("body");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    let edited = run_compile(Some(&cache), "", &two_sources(HELPER_BODY_V2));
    assert_eq!(
        edited.generate_calls,
        vec!["Helper.as".to_string()],
        "stable signature: only the edited unit recompiles"
    );
    let stats = edited.stats.expect("cache on");
    assert_eq!(stats.stable_signature_updates, 1);
    assert_eq!(stats.hits, 1, "dependent Main stays fresh");
    let clean = run_compile(None, "", &two_sources(HELPER_BODY_V2));
    assert_eq!(edited.bytes, clean.bytes, "cached output == clean output");
    assert_ne!(edited.bytes, cold.bytes, "body edit changes the output");
}

#[test]
fn api_edit_regenerates_dependents() {
    let dir = scratch("api");
    let cache = dir.join("cache");
    let _cold = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    let edited = run_compile(Some(&cache), "", &two_sources(HELPER_API_V2));
    assert_eq!(
        edited.generate_calls.len(),
        2,
        "signature change invalidates the dependent too: {:?}",
        edited.generate_calls
    );
    let stats = edited.stats.expect("cache on");
    assert_eq!(stats.stable_signature_updates, 0);
    assert!(stats.updates >= 1);
    assert_eq!(stats.hits, 0);
    let clean = run_compile(None, "", &two_sources(HELPER_API_V2));
    assert_eq!(edited.bytes, clean.bytes, "cached output == clean output");
}

#[test]
fn cache_off_by_default_never_touches_disk() {
    let dir = scratch("off");
    let cache = dir.join("cache");
    for _ in 0..2 {
        let run = run_compile(None, "", &two_sources(HELPER_V1));
        assert_eq!(run.generate_calls.len(), 2);
        assert!(run.stats.is_none());
    }
    assert!(!cache.exists(), "no cache dir created while disabled");
}

#[test]
fn corrupt_entry_falls_back_to_clean_generate() {
    let dir = scratch("corrupt");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    let entries = cache.join("entries");
    for entry in std::fs::read_dir(&entries).expect("entries dir").flatten() {
        std::fs::write(entry.path(), b"garbage").expect("corrupt entry");
    }
    let recovered = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    assert_eq!(
        recovered.generate_calls.len(),
        2,
        "corrupt entries regenerate"
    );
    assert_eq!(recovered.bytes, cold.bytes);
    // The rewrite heals the cache: a third run hits again.
    let warm = run_compile(Some(&cache), "", &two_sources(HELPER_V1));
    assert!(warm.generate_calls.is_empty());
    assert_eq!(warm.bytes, cold.bytes);
}

#[test]
fn options_change_misses_and_rebuilds() {
    let dir = scratch("options");
    let cache = dir.join("cache");
    let cold = run_compile(Some(&cache), "strict=false", &two_sources(HELPER_V1));
    let changed = run_compile(Some(&cache), "strict=true", &two_sources(HELPER_V1));
    assert_eq!(
        changed.generate_calls.len(),
        2,
        "options are part of the key"
    );
    assert_eq!(changed.bytes, cold.bytes, "same sources, same output");
    let warm = run_compile(Some(&cache), "strict=true", &two_sources(HELPER_V1));
    assert!(warm.generate_calls.is_empty(), "new options now cached");
}

#[test]
fn component_view_change_invalidates_without_source_change() {
    // Gap 3 regression: the harvested component view changes (here
    // the `label` property type) while source text, symbols, and
    // external classes stay identical. Keys-only hashing stale-hit
    // this case; the view contents must miss and regenerate.
    let dir = scratch("view");
    let cache = dir.join("cache");
    let view_source = "def app.Main\nuseview spark.components.Button\nbody-main\n";
    let sources = [("Main.as", view_source)];

    let cold = run_compile_view(Some(&cache), "", &sources, "String");
    assert_eq!(cold.generate_calls, vec!["Main.as".to_string()]);

    let warm = run_compile_view(Some(&cache), "", &sources, "String");
    assert!(
        warm.generate_calls.is_empty(),
        "identical view must hit: {:?}",
        warm.generate_calls
    );
    assert_eq!(warm.bytes, cold.bytes);

    let changed = run_compile_view(Some(&cache), "", &sources, "int");
    assert_eq!(
        changed.generate_calls,
        vec!["Main.as".to_string()],
        "view-only change must regenerate, not stale-hit"
    );
    assert_eq!(changed.stats.expect("cache on").hits, 0);
    assert_ne!(changed.bytes, cold.bytes, "view change moves the output");

    let clean = run_compile_view(None, "", &sources, "int");
    assert_eq!(changed.bytes, clean.bytes, "cached output == clean output");

    let rewarm = run_compile_view(Some(&cache), "", &sources, "int");
    assert!(rewarm.generate_calls.is_empty(), "new view now cached");
    assert_eq!(rewarm.bytes, clean.bytes);
}
