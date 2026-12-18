//! Slice-9 SWC passthrough split (FLEX-1): SWC `generate` is a
//! no-op once parse1 captured bytes, so the split exists to
//! keep SWC units from poisoning mixed-sweep admission — not
//! for speedup. Identity jobs=1 vs jobs=4 (incl. payload
//! bytes), counters proving the split fires, stage-isolated
//! timing (printed, not asserted), generate-error equivalence.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<&String> = unit.referenced_names.iter().collect();
    referenced.sort();
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             diags={:?} ctx={:?} gen_text={:?}",
            unit.source_name,
            unit.workflow,
            unit.definitions,
            unit.dependencies,
            unit.dependency_kinds,
            unit.defined_classes,
            referenced,
            unit.diagnostics,
            attrs,
            unit.generated_text,
        ),
        unit.bytes.clone(),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    symbols: HashMap<String, String>,
    marks: Vec<String>,
    errors: Vec<String>,
}

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn mixed_roots() -> Vec<Source> {
    vec![
        Source::inline(
            "pkg/Alpha.as",
            mime::AS,
            "package pkg { public class Alpha { public var x:int; } }",
        ),
        Source::inline(
            "pkg/Beta.as",
            mime::AS,
            "package pkg { public class Beta extends Alpha { public var a:Alpha; } }",
        ),
        Source::inline("pkg/Foo.abc", mime::ABC, "FAKE-ABC-PAYLOAD-ONE"),
        Source::inline("pkg/Bar.abc", mime::ABC, "FAKE-ABC-PAYLOAD-TWO"),
    ]
}

fn run_mixed(
    jobs: usize,
    conservative: bool,
    asc_counts: &Arc<Counters>,
    swc_counts: &Arc<Counters>,
) -> Outcome {
    let asc = Counting {
        inner: Box::new(AscAdapter::new().with_strict(false)),
        counts: Arc::clone(asc_counts),
    };
    let swc = Counting {
        inner: Box::new(SwcAdapter::new()),
        counts: Arc::clone(swc_counts),
    };
    let (mxml, css) = (MxmlAdapter::new(), CssAdapter::new());
    let config = CompileConfig {
        conservative,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, units, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let compiled = driver.compile(mixed_roots(), &mut symbols, &mut pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        match compiled {
            Ok(link) => (
                "Ok".to_string(),
                link.units.iter().map(unit_projection).collect(),
                errors,
            ),
            Err(e) => (format!("Err({e})"), Vec::new(), errors),
        }
    };
    Outcome {
        result,
        units,
        symbols: symbols.definitions.clone(),
        marks: bench.marks.clone(),
        errors,
    }
}

#[test]
fn mixed_asc_swc_batch1_identical_and_split_fires() {
    let asc_counts = Arc::new(Counters::default());
    let swc_counts = Arc::new(Counters::default());
    let serial = run_mixed(1, true, &asc_counts, &swc_counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, bytes)| text.contains("Foo.abc")
                && bytes == &Some(b"FAKE-ABC-PAYLOAD-ONE".to_vec())),
        "payload fixture not exercised: {:?}",
        serial.units
    );
    assert!(
        asc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "asc split fires at jobs=1 too (pool of one, FLEX-253)"
    );
    assert!(
        swc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "swc split fires at jobs=1 too"
    );
    let parallel = run_mixed(4, true, &asc_counts, &swc_counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        asc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "asc split must fire"
    );
    assert!(
        swc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "swc split must fire"
    );
}

#[test]
fn mixed_asc_swc_batch2_identical() {
    let asc_counts = Arc::new(Counters::default());
    let swc_counts = Arc::new(Counters::default());
    let serial = run_mixed(1, false, &asc_counts, &swc_counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    let parallel = run_mixed(4, false, &asc_counts, &swc_counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        swc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "batch2 swc run must fire"
    );
}

/// Stage-isolated timing (printed, not asserted): with bytes
/// already captured by parse1 (the driver-normal path) SWC
/// generate is a no-op; with bytes absent it is a file read.
#[test]
fn swc_generate_stage_timing_and_identity() {
    let swc = SwcAdapter::new();
    let symbols = SymbolTable::default();
    let mk_sources = |n: usize| -> Vec<Source> {
        (0..n)
            .map(|i| Source::inline(format!("pkg/P{i}.abc"), mime::ABC, format!("PAYLOAD-{i}")))
            .collect()
    };

    // Bytes-present path (parse1 first, as the driver does).
    let sources = mk_sources(16);
    let mut serial_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut symbols_mut = SymbolTable::default();
    for (s, u) in sources.iter().zip(serial_units.iter_mut()) {
        swc.parse1(s, u, &mut symbols_mut).expect("parse1");
    }
    let t0 = Instant::now();
    for (s, u) in sources.iter().zip(serial_units.iter_mut()) {
        swc.generate(s, u, &mut symbols_mut)
            .expect("serial generate");
    }
    let serial_elapsed = t0.elapsed();

    let mut split_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut symbols_mut2 = SymbolTable::default();
    for (s, u) in sources.iter().zip(split_units.iter_mut()) {
        swc.parse1(s, u, &mut symbols_mut2).expect("parse1");
    }
    let t0 = Instant::now();
    for (s, u) in sources.iter().zip(split_units.iter_mut()) {
        let prepared = SubCompiler::generate_prepare_one(&swc, s, u, &symbols).expect("prepare");
        // Payload-only prepared entries carry no records, so
        // the emit half alone reproduces serial `generate`.
        SubCompiler::generate_emit_one(&swc, s, u, &prepared, &symbols).expect("emit");
    }
    let split_elapsed = t0.elapsed();
    eprintln!(
        "swc generate (bytes present, 16 units): serial generate {serial_elapsed:?} split {split_elapsed:?}"
    );
    let serial_bytes: Vec<_> = serial_units.iter().map(|u| u.bytes.clone()).collect();
    let split_bytes: Vec<_> = split_units.iter().map(|u| u.bytes.clone()).collect();
    assert_eq!(serial_bytes, split_bytes);

    // Bytes-absent path (direct generate, no parse1): file reads.
    let dir = std::env::temp_dir().join(format!("flex-jobs-swc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let mut file_sources = Vec::new();
    for i in 0..16 {
        let path = dir.join(format!("P{i}.abc"));
        std::fs::write(&path, format!("FILE-PAYLOAD-{i}")).expect("write abc");
        file_sources.push(Source::file(path, mime::ABC));
    }
    let mut serial_units: Vec<CompilationUnit> = file_sources
        .iter()
        .map(CompilationUnit::for_source)
        .collect();
    let mut symbols_mut = SymbolTable::default();
    let t0 = Instant::now();
    for (s, u) in file_sources.iter().zip(serial_units.iter_mut()) {
        swc.generate(s, u, &mut symbols_mut)
            .expect("serial generate load");
    }
    let serial_elapsed = t0.elapsed();
    let mut split_units: Vec<CompilationUnit> = file_sources
        .iter()
        .map(CompilationUnit::for_source)
        .collect();
    let t0 = Instant::now();
    for (s, u) in file_sources.iter().zip(split_units.iter_mut()) {
        let prepared =
            SubCompiler::generate_prepare_one(&swc, s, u, &symbols).expect("prepare load");
        SubCompiler::generate_emit_one(&swc, s, u, &prepared, &symbols).expect("emit load");
    }
    let split_elapsed = t0.elapsed();
    eprintln!(
        "swc generate (bytes absent, 16 files): serial generate {serial_elapsed:?} split {split_elapsed:?}"
    );
    let serial_bytes: Vec<_> = serial_units.iter().map(|u| u.bytes.clone()).collect();
    let split_bytes: Vec<_> = split_units.iter().map(|u| u.bytes.clone()).collect();
    assert_eq!(serial_bytes, split_bytes);
    let _ = std::fs::remove_dir_all(&dir);

    // Generate-stage error equivalence (missing file, no bytes).
    let missing = Source::file(dir.join("nope.abc"), mime::ABC);
    let mut unit = CompilationUnit::for_source(&missing);
    let mut syms = SymbolTable::default();
    let serial_err = swc
        .generate(&missing, &mut unit, &mut syms)
        .expect_err("load must fail");
    let unit2 = CompilationUnit::for_source(&missing);
    let prepare_err = SubCompiler::generate_prepare_one(&swc, &missing, &unit2, &symbols)
        .expect_err("prepare load must fail");
    assert_eq!(serial_err.to_string(), prepare_err.to_string());
}
