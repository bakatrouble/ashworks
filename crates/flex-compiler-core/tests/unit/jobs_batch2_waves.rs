//! Slice-10 audit witnesses (FLEX-1): batch2 waves under
//! budget starvation (`factor=1`/`10`) and mixed mimes produce
//! multi-block stage waves — still stage-monotonic in source
//! order with each stage in one contiguous block (probe over
//! the full suites found no non-contiguous wave; see the
//! slice-10 section in `docs/workflow/parallelize.md`). These
//! tests pin, at jobs=4, counting proof the slice-7 contiguous
//! runs fire on those shapes. (jobs=1 equality cut by FLEX-261.)

use std::sync::Arc;
use std::sync::atomic::Ordering;

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink, RecordingBenchmark,
    Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

struct Outcome {
    result: String,
    errors: Vec<String>,
}

fn compile_b2_factor(
    jobs: usize,
    factor: u32,
    roots: &[Source],
    counts: &Arc<Counters>,
) -> Outcome {
    let counting = Counting {
        inner: Box::new(AscAdapter::new().with_strict(false)),
        counts: Arc::clone(counts),
    };
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative: false,
        benchmark_details: 5,
        factor,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let compiled = driver.compile(roots.to_vec(), &mut symbols, &mut pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        match compiled {
            Ok(_link) => ("Ok".to_string(), errors),
            Err(e) => (format!("Err({e})"), errors),
        }
    };
    Outcome { result, errors }
}

fn assert_firing_at_jobs4(label: &str, factor: u32, roots: &[Source]) {
    let counts = Arc::new(Counters::default());
    let outcome = compile_b2_factor(4, factor, roots, &counts);
    assert_eq!(
        outcome.result,
        "Ok",
        "{label}: {}",
        outcome.errors.join("; ")
    );
    for (name, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(
            c.load(Ordering::SeqCst) >= 1,
            "{label}: {name} batch must fire"
        );
    }
    assert!(
        counts.analyze.load(Ordering::SeqCst) >= 1,
        "{label}: analyze run must fire at jobs=4"
    );
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "{label}: generate run must fire at jobs=4"
    );
}

fn as_unit(name: &str, cls: &str, pad: usize) -> Source {
    let padding = "/*".to_string() + &"x".repeat(pad) + "*/";
    Source::inline(
        name,
        mime::AS,
        format!("package pkg {{ {padding} public class {cls} {{ public var v:int; }} }}"),
    )
}

#[test]
fn batch2_factor1_starved_waves_fire() {
    let roots: Vec<Source> = (0..6)
        .map(|i| as_unit(&format!("pkg/U{i}.as"), &format!("U{i}"), 40))
        .collect();
    assert_firing_at_jobs4("factor1-as", 1, &roots);
}

#[test]
fn batch2_abc_race_factor1_fires() {
    let roots = vec![
        as_unit("pkg/A1.as", "A1", 40),
        Source::inline("pkg/Lib1.abc", mime::ABC, "PAYLOAD-1"),
        as_unit("pkg/A2.as", "A2", 40),
        Source::inline("pkg/Lib2.abc", mime::ABC, "PAYLOAD-2"),
        as_unit("pkg/A3.as", "A3", 40),
    ];
    assert_firing_at_jobs4("abc-race-factor1", 1, &roots);
}

#[test]
fn batch2_mxml_as_factor10_fires() {
    let mxml = |name: &str| {
        Source::inline(
            name,
            mime::MXML,
            "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>",
        )
    };
    let roots = vec![
        as_unit("pkg/M1.as", "M1", 30),
        mxml("App1.mxml"),
        as_unit("pkg/M2.as", "M2", 30),
        mxml("App2.mxml"),
        as_unit("pkg/M3.as", "M3", 30),
    ];
    assert_firing_at_jobs4("mxml-as-factor10", 10, &roots);
}
