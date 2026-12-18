//! Slice-8 non-Asc adapters (FLEX-1): i18n/CSS/FXG/MXML batch
//! hooks fire at jobs=4 (counting wrapper) and full projections
//! are identical jobs=1 vs jobs=4, batch1 and batch2, including
//! mixed-adapter compiles.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, FxgAdapter, I18nAdapter,
    MxmlAdapter, NoPreLink, RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<&String> = unit.referenced_names.iter().collect();
    referenced.sort();
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    let rs = &unit.resolve_state;
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} ticket={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?} assets={:?} bundles={:?}",
            unit.source_name,
            unit.workflow,
            unit.definitions,
            unit.dependencies,
            unit.dependency_kinds,
            unit.defined_classes,
            referenced,
            unit.implements_interfaces,
            unit.implements_entry_ordinal,
            unit.interface_first_dep,
            unit.file_private_ticket,
            unit.placeholders,
            unit.diagnostics,
            attrs,
            rs.inheritance_history,
            rs.namespace_history,
            rs.type_history,
            rs.expression_history,
            rs.ambiguous,
            rs.import_packages,
            rs.import_definitions,
            unit.generated_text,
            unit.embeds,
            unit.embed_classes,
            unit.assets,
            unit.resource_bundle_history,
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

fn finish(
    compiled: Result<flex_compiler_core::LinkInput, flex_compiler_core::CompileError>,
    errors: Vec<String>,
    symbols: &SymbolTable,
    marks: Vec<String>,
) -> Outcome {
    let (result, units) = match compiled {
        Ok(link) => (
            "Ok".to_string(),
            link.units.iter().map(unit_projection).collect(),
        ),
        Err(e) => (format!("Err({e})"), Vec::new()),
    };
    Outcome {
        result,
        units,
        symbols: symbols.definitions.clone(),
        marks,
        errors,
    }
}

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn counting<A: SubCompiler + Send + Sync + 'static>(inner: A, counts: &Arc<Counters>) -> Counting {
    Counting {
        inner: Box::new(inner),
        counts: Arc::clone(counts),
    }
}

fn run_with(
    jobs: usize,
    conservative: bool,
    roots: Vec<Source>,
    compilers: Vec<&dyn SubCompiler>,
    symbols: &mut SymbolTable,
) -> Outcome {
    let config = CompileConfig {
        conservative,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut pre = NoPreLink;
    let (compiled, errors) = {
        let mut driver = Driver::new(config, compilers, &mut bench);
        let compiled = driver.compile(roots, symbols, &mut pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        (compiled, errors)
    };
    finish(compiled, errors, symbols, bench.marks.clone())
}

#[test]
fn i18n_hooks_fire_and_identical() {
    let run = |jobs: usize, counts: &Arc<Counters>| -> Outcome {
        let i18n = counting(
            I18nAdapter::with_locales(vec!["en_US".to_string(), "ja_JP".to_string()]),
            counts,
        );
        let mut symbols = SymbolTable::default();
        run_with(
            jobs,
            true,
            vec![
                Source::inline("core.properties", mime::PROPERTIES, "title=Hello\n"),
                Source::inline("msgs.properties", mime::PROPERTIES, "k=v\n"),
            ],
            vec![&i18n as &dyn SubCompiler],
            &mut symbols,
        )
    };
    let counts = Arc::new(Counters::default());
    let serial = run(1, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        counts.analyze.load(Ordering::SeqCst) >= 1,
        "i18n analyze_batch fires at jobs=1 too (pool of one, FLEX-253)"
    );
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "i18n generate_prepare_batch fires at jobs=1 too"
    );
    let parallel = run(4, &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.analyze.load(Ordering::SeqCst) >= 1,
        "i18n analyze_batch must fire"
    );
    assert!(
        counts.parse2.load(Ordering::SeqCst) >= 1,
        "i18n parse2_batch must fire"
    );
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "i18n generate split must fire"
    );
}

#[test]
fn css_generate_split_identical_and_fires() {
    let run = |jobs: usize, counts: &Arc<Counters>| -> Outcome {
        let css = counting(CssAdapter::new(), counts);
        let mut symbols = SymbolTable::default();
        run_with(
            jobs,
            true,
            vec![
                Source::inline("Main.css", mime::CSS, "global { color: red; }"),
                Source::inline("Other.css", mime::CSS, "Button { color: blue; }"),
            ],
            vec![&css as &dyn SubCompiler],
            &mut symbols,
        )
    };
    let counts = Arc::new(Counters::default());
    let serial = run(1, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "css generate split fires at jobs=1 too (pool of one, FLEX-253)"
    );
    let parallel = run(4, &counts);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn fxg_generate_split_identical_and_fires() {
    let fxg_text = |w: &str| {
        format!(
            "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"{w}\" viewHeight=\"80\"><Rect x=\"1\" y=\"2\" width=\"30\" height=\"40\"/></Graphic>"
        )
    };
    let run = |jobs: usize, counts: &Arc<Counters>| -> Outcome {
        let fxg = counting(FxgAdapter::new(), counts);
        let mut symbols = SymbolTable::default();
        run_with(
            jobs,
            true,
            vec![
                Source::inline("fxg/views/A.fxg", mime::FXG, fxg_text("100")),
                Source::inline("fxg/views/B.fxg", mime::FXG, fxg_text("200")),
            ],
            vec![&fxg as &dyn SubCompiler],
            &mut symbols,
        )
    };
    let counts = Arc::new(Counters::default());
    let serial = run(1, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "fxg generate split fires at jobs=1 too (pool of one, FLEX-253)"
    );
    let parallel = run(4, &counts);
    assert_same_outcome(&serial, &parallel);
}

fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "spark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{public class SystemManager{}}";
    let dir = std::env::temp_dir().join(format!("flex-jobs-adapters-stubs-{}", std::process::id()));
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
        Source::inline(
            "Main.mxml",
            mime::MXML,
            "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>",
        ),
        Source::inline(
            "Second.mxml",
            mime::MXML,
            "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>",
        ),
        Source::inline("Main.css", mime::CSS, "global { color: red; }"),
        Source::inline("Other.css", mime::CSS, "Button { color: blue; }"),
    ]
}

struct TripleCounts {
    asc: Arc<Counters>,
    mxml: Arc<Counters>,
    css: Arc<Counters>,
}

fn run_mixed(jobs: usize, conservative: bool, counts: &TripleCounts) -> Outcome {
    let asc = counting(AscAdapter::new().with_strict(false), &counts.asc);
    let mxml = counting(MxmlAdapter::new(), &counts.mxml);
    let css = counting(CssAdapter::new(), &counts.css);
    let swc = SwcAdapter::new();
    let mut symbols = stub_symbols();
    run_with(
        jobs,
        conservative,
        mixed_roots(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut symbols,
    )
}

#[test]
fn mixed_adapters_batch1_identical_and_fire() {
    let counts = TripleCounts {
        asc: Arc::new(Counters::default()),
        mxml: Arc::new(Counters::default()),
        css: Arc::new(Counters::default()),
    };
    let serial = run_mixed(1, true, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        counts.asc.prepare.load(Ordering::SeqCst) >= 1,
        "asc split fires at jobs=1 too (pool of one, FLEX-253)"
    );
    assert!(
        counts.mxml.prepare.load(Ordering::SeqCst) >= 1,
        "mxml split fires at jobs=1 too"
    );
    assert!(
        counts.css.prepare.load(Ordering::SeqCst) >= 1,
        "css split fires at jobs=1 too"
    );
    let parallel = run_mixed(4, true, &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.asc.prepare.load(Ordering::SeqCst) >= 1,
        "asc split must fire"
    );
    assert!(
        counts.mxml.prepare.load(Ordering::SeqCst) >= 1,
        "mxml split must fire"
    );
    assert!(
        counts.mxml.parse2.load(Ordering::SeqCst) >= 1,
        "mxml parse2 must fire"
    );
    assert!(
        counts.css.prepare.load(Ordering::SeqCst) >= 1,
        "css split must fire"
    );
}

#[test]
fn mixed_adapters_batch2_identical() {
    let counts = TripleCounts {
        asc: Arc::new(Counters::default()),
        mxml: Arc::new(Counters::default()),
        css: Arc::new(Counters::default()),
    };
    let serial = run_mixed(1, false, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    let parallel = run_mixed(4, false, &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.mxml.parse2.load(Ordering::SeqCst) >= 1,
        "batch2 mxml parse2 run must fire"
    );
    assert!(
        counts.asc.prepare.load(Ordering::SeqCst) >= 1,
        "batch2 asc generate run must fire"
    );
}

#[test]
fn mixed_error_determinism() {
    let run = |jobs: usize| -> Outcome {
        let asc = counting(
            AscAdapter::new().with_strict(false),
            &Arc::new(Counters::default()),
        );
        let mxml = counting(MxmlAdapter::new(), &Arc::new(Counters::default()));
        let css = counting(CssAdapter::new(), &Arc::new(Counters::default()));
        let swc = SwcAdapter::new();
        let mut symbols = stub_symbols();
        run_with(
            jobs,
            true,
            vec![
                Source::inline(
                    "pkg/Good.as",
                    mime::AS,
                    "package pkg { public class Good { public var v:int; } }",
                ),
                Source::inline(
                    "Bad.mxml",
                    mime::MXML,
                    "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">",
                ),
                Source::inline(
                    "pkg/Bad.as",
                    mime::AS,
                    "package pkg { public class Bad { public function broken( { } }",
                ),
            ],
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut symbols,
        )
    };
    let serial = run(1);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = run(4);
    assert_same_outcome(&serial, &parallel);
}
