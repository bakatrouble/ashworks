//! FLEX-253 (superseding slice 36): a mixed Generate sweep
//! with a singleton compiler group prepares every group on
//! the resolved pool at every `jobs` — there is no decline
//! path (size-1 hooks used to decline, wasting earlier-group
//! prepares; now the prepare executes on the pool instead).
//! Outcome stays identical jobs=1 vs jobs=4.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink, RecordingBenchmark,
    Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

type Outcome = (bool, Vec<(String, Option<Vec<u8>>, usize)>);

fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "spark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{public class SystemManager{}}";
    let dir = std::env::temp_dir().join(format!("flex-jobs-decline-stubs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            let _ = std::fs::write(&path, text);
            symbols.define(qname, &path.to_string_lossy());
        }
    }
    symbols.define("spark.components.SkinnableContainer", "framework.swc");
    symbols
}

fn run(jobs: usize, counts: &Arc<Counters>) -> Outcome {
    let counting = Counting {
        inner: Box::new(AscAdapter::new().with_strict(false)),
        counts: Arc::clone(counts),
    };
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative: true,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = stub_symbols();
    let roots = vec![
        Source::inline(
            "pkg/Alpha.as",
            mime::AS,
            "package pkg { public class Alpha { public var x:int; } }".to_string(),
        ),
        Source::inline(
            "pkg/Beta.as",
            mime::AS,
            "package pkg { public class Beta { public var y:int; } }".to_string(),
        ),
        Source::inline(
            "Main.mxml",
            mime::MXML,
            "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>".to_string(),
        ),
    ];
    let compiled = {
        let mut driver = Driver::new(
            config,
            vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        driver.compile(roots, &mut symbols, &mut pre)
    };
    match compiled {
        Ok(link) => (
            true,
            link.units
                .iter()
                .map(|u| (u.source_name.clone(), u.bytes.clone(), u.diagnostics.len()))
                .collect(),
        ),
        Err(_) => (false, Vec::new()),
    }
}

#[test]
fn singleton_group_prepares_on_pool() {
    let serial_counts = Arc::new(Counters::default());
    let serial = run(1, &serial_counts);
    let parallel_counts = Arc::new(Counters::default());
    let parallel = run(4, &parallel_counts);
    assert!(serial.0, "serial compile failed");
    assert_eq!(serial, parallel, "jobs=1 vs jobs=4 outcomes differ");
    assert!(
        serial_counts.prepare.load(Ordering::SeqCst) >= 1,
        "Asc group prepares at jobs=1 too (pool of one, FLEX-253)"
    );
    assert!(
        parallel_counts.prepare.load(Ordering::SeqCst) >= 1,
        "Asc group prepares at jobs=4 (singleton MXML group no longer declines)"
    );
}
