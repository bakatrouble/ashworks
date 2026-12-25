//! Preprocess-peek reachability (residuals): adapters
//! whose `parse1` seeds the symbol table shift later units'
//! parse keys away from their preprocess-entry keys, so the
//! peek (keyed at preprocess entry) never finds the
//! entry stored under the parse1-entry key and eligible
//! `preprocess` runs live on every warm compile.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, SubCompiler,
    SymbolTable, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

#[derive(Debug, Default)]
struct Calls {
    preprocess: Vec<String>,
    parse1: Vec<String>,
    generate: Vec<String>,
}

/// Fake whose `parse1` records one definition on the unit and,
/// for unit A only, seeds unit B's qname into the shared symbol
/// table (the MXML `parse1_seeds_symbols` shape).
struct Fake {
    calls: Arc<Mutex<Calls>>,
}

impl SubCompiler for Fake {
    fn name(&self) -> &'static str {
        "fake-peek-cache"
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

    fn parse1_seeds_symbols(&self) -> bool {
        true
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        self.calls
            .lock()
            .unwrap()
            .preprocess
            .push(source.name.clone());
        // Validation-only: the text must load (the eligibility contract).
        source
            .load_text()
            .map_err(|_| CompileError::SubCompilerFailed {
                stage: ash_resolve::Stage::Preprocess,
                source: source.name.clone(),
                message: "unreadable".to_string(),
                kind: ash_resolve::SubCompilerFailureKind::Other,
                records: Vec::new(),
            })?;
        Ok(())
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.calls.lock().unwrap().parse1.push(source.name.clone());
        let text = source.load_text().unwrap_or_default();
        for line in text.lines() {
            if let Some(qname) = line.strip_prefix("class ") {
                unit.defs
                    .add_top_level(ash_ids::QName::parse_any(qname.trim()));
            }
        }
        if source.name.ends_with("A.as") {
            symbols.define_str("pkg.b.B", &source.name.clone());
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
        self.calls
            .lock()
            .unwrap()
            .generate
            .push(source.name.clone());
        unit.generated.set_bytes(
            format!(
                "defs={}",
                unit.defs
                    .definitions()
                    .map(|q| q.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .into_bytes(),
        );
        Ok(())
    }

    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
}

fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-peek-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::write(dir.join("A.as"), "class pkg.a.A\n").expect("A.as");
    std::fs::write(dir.join("B.as"), "class pkg.b.B\n").expect("B.as");
    dir
}

fn run(dir: &std::path::Path, cache: Option<&std::path::Path>) -> (Calls, Vec<Vec<u8>>) {
    let calls = Arc::new(Mutex::new(Calls::default()));
    let fake = Fake {
        calls: Arc::clone(&calls),
    };
    let config = CompileConfig {
        incremental_cache_dir: cache.map(std::path::Path::to_path_buf),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let compilers: Vec<&dyn SubCompiler> = vec![&fake];
    let mut driver = Driver::new(config, compilers, &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::file(dir.join("A.as"), mime::AS),
        Source::file(dir.join("B.as"), mime::AS),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let bytes = link
        .units
        .iter()
        .map(|u| u.generated.bytes().expect("bytes").to_vec())
        .collect();
    (std::mem::take(&mut *calls.lock().unwrap()), bytes)
}

#[test]
fn warm_preprocess_peek_skips_eligible_preprocess_for_seeded_later_units() {
    let dir = scratch();
    let cache = dir.join("cache");
    let (cold_calls, cold_bytes) = run(&dir, Some(&cache));
    assert_eq!(cold_calls.preprocess.len(), 2, "cold preprocess runs live");
    assert_eq!(cold_calls.parse1.len(), 2);
    // A: peek==parse key (1 file). B: parse1 seeding moved its
    // parse key, so the entry is stored under both keys (2 files).
    let parsed_files = std::fs::read_dir(cache.join("parsed"))
        .expect("parsed dir")
        .count();
    assert_eq!(
        parsed_files, 3,
        "B's entry dual-stored under peek+parse keys"
    );
    let (warm_calls, warm_bytes) = run(&dir, Some(&cache));
    assert_eq!(warm_bytes, cold_bytes, "warm bytes == cold bytes");
    assert_eq!(
        warm_calls.parse1.len(),
        0,
        "warm parse1 skipped: {warm_calls:?}"
    );
    assert_eq!(
        warm_calls.preprocess.len(),
        0,
        "warm preprocess peek skips both units: {:?}",
        warm_calls.preprocess
    );
    let (clean_calls, clean_bytes) = run(&dir, None);
    assert_eq!(clean_bytes, cold_bytes, "clean bytes == cold bytes");
    assert_eq!(clean_calls.preprocess.len(), 2);
}
