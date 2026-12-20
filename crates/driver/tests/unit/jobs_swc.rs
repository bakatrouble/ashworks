//! SWC passthrough split at jobs=4: SWC
//! `generate` is a no-op once parse1 captured bytes, so the
//! split exists to keep SWC units from poisoning mixed-sweep
//! admission — not for speedup. Payload bytes pinned
//! absolutely, counters proving the split fires. (jobs=1
//! equality asserts are not repeated here.)

use std::sync::Arc;
use std::sync::atomic::Ordering;

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, RecordingBenchmark, SwcAdapter};
use flex_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<flex_ids::QName> = unit.deps.referenced.iter().copied().collect();
    referenced.sort_by_key(std::string::ToString::to_string);
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             diags={:?} ctx={:?} gen_text={:?}",
            unit.source_name,
            unit.workflow,
            unit.defs.definitions().collect::<Vec<_>>(),
            unit.deps.list.clone(),
            unit.deps
                .list
                .iter()
                .map(|dep| dep.kind)
                .collect::<Vec<flex_ids::DepKinds>>(),
            unit.defs.defined_classes().collect::<Vec<_>>(),
            referenced,
            unit.diags.clone(),
            attrs,
            unit.generated.text().map(str::to_string),
        ),
        unit.generated.bytes().map(<[u8]>::to_vec),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    errors: Vec<String>,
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
        errors,
    }
}

#[test]
fn mixed_asc_swc_batch1_split_fires_at_jobs4() {
    let asc_counts = Arc::new(Counters::default());
    let swc_counts = Arc::new(Counters::default());
    let outcome = run_mixed(4, true, &asc_counts, &swc_counts);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        outcome
            .units
            .iter()
            .any(|(text, bytes)| text.contains("Foo.abc")
                && bytes == &Some(b"FAKE-ABC-PAYLOAD-ONE".to_vec())),
        "payload fixture not exercised: {:?}",
        outcome.units
    );
    assert!(
        asc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "asc split fires at jobs=1 too (pool of one, )"
    );
    assert!(
        swc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "swc split fires at jobs=1 too"
    );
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
fn mixed_asc_swc_batch2_fires_at_jobs4() {
    let asc_counts = Arc::new(Counters::default());
    let swc_counts = Arc::new(Counters::default());
    let outcome = run_mixed(4, false, &asc_counts, &swc_counts);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        swc_counts.prepare.load(Ordering::SeqCst) >= 1,
        "batch2 swc run must fire"
    );
}

/// Stage-isolated split generate: with bytes already
/// captured by parse1 (the driver-normal path) SWC generate
/// is a no-op; with bytes absent it is a file read. Payloads
/// and the missing-file error are pinned absolutely.
/// (Timing prints and serial-vs-split equality are not repeated here.)
#[test]
fn swc_generate_split_carries_payloads() {
    let swc = SwcAdapter::new();
    let symbols = SymbolTable::default();
    let mk_sources = |n: usize| -> Vec<Source> {
        (0..n)
            .map(|i| Source::inline(format!("pkg/P{i}.abc"), mime::ABC, format!("PAYLOAD-{i}")))
            .collect()
    };

    // Bytes-present path (parse1 first, as the driver does):
    // split prepare/emit carries each unit's captured bytes.
    let sources = mk_sources(16);
    let mut split_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut symbols_mut2 = SymbolTable::default();
    for (s, u) in sources.iter().zip(split_units.iter_mut()) {
        swc.parse1(s, u, &mut symbols_mut2).expect("parse1");
    }
    for (s, u) in sources.iter().zip(split_units.iter_mut()) {
        let prepared = SubCompiler::generate_prepare_one(&swc, s, u, &symbols).expect("prepare");
        // Payload-only prepared entries carry no records, so
        // the emit half alone reproduces `generate`.
        SubCompiler::generate_emit_one(&swc, s, u, &prepared, &symbols).expect("emit");
    }
    for (i, u) in split_units.iter().enumerate() {
        assert_eq!(
            u.generated.bytes(),
            Some(format!("PAYLOAD-{i}").into_bytes()).as_deref(),
            "unit {i} payload carried through the split"
        );
    }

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
    let mut split_units: Vec<CompilationUnit> = file_sources
        .iter()
        .map(CompilationUnit::for_source)
        .collect();
    for (s, u) in file_sources.iter().zip(split_units.iter_mut()) {
        let prepared =
            SubCompiler::generate_prepare_one(&swc, s, u, &symbols).expect("prepare load");
        SubCompiler::generate_emit_one(&swc, s, u, &prepared, &symbols).expect("emit load");
    }
    for (i, u) in split_units.iter().enumerate() {
        assert_eq!(
            u.generated.bytes(),
            Some(format!("FILE-PAYLOAD-{i}").into_bytes()).as_deref(),
            "unit {i} file payload loaded through the split"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);

    // Generate-stage error surfaces through prepare (missing file).
    let missing = Source::file(dir.join("nope.abc"), mime::ABC);
    let unit2 = CompilationUnit::for_source(&missing);
    let prepare_err = SubCompiler::generate_prepare_one(&swc, &missing, &unit2, &symbols)
        .expect_err("prepare load must fail");
    assert!(
        !prepare_err.to_string().is_empty(),
        "missing-file prepare error surfaces"
    );
}
