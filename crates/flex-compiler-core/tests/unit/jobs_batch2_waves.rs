//! Slice-10 audit witnesses (FLEX-1): batch2 waves under
//! budget starvation (`factor=1`/`10`) and mixed mimes produce
//! multi-block stage waves — still stage-monotonic in source
//! order with each stage in one contiguous block (probe over
//! the full suites found no non-contiguous wave; see the
//! slice-10 section in `docs/workflow/parallelize.md`). These
//! tests pin jobs=1 vs jobs=4 identity on those shapes with
//! counting proof the slice-7 contiguous runs fire.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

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
    let rs = &unit.resolve_state;
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} ticket={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?}",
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
    let (result, units, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let compiled = driver.compile(roots.to_vec(), &mut symbols, &mut pre);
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

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn assert_identity_and_firing(label: &str, factor: u32, roots: &[Source]) {
    let counts = Arc::new(Counters::default());
    let serial = compile_b2_factor(1, factor, roots, &counts);
    assert_eq!(serial.result, "Ok", "{label}: {}", serial.errors.join("; "));
    for (name, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(
            c.load(Ordering::SeqCst) >= 1,
            "{label}: {name} batch must fire at jobs=1 too (pool of one, FLEX-253)"
        );
    }
    let parallel = compile_b2_factor(4, factor, roots, &counts);
    assert_same_outcome(&serial, &parallel);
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
fn batch2_factor1_starved_waves_identical() {
    let roots: Vec<Source> = (0..6)
        .map(|i| as_unit(&format!("pkg/U{i}.as"), &format!("U{i}"), 40))
        .collect();
    assert_identity_and_firing("factor1-as", 1, &roots);
}

#[test]
fn batch2_abc_race_factor1_identical() {
    let roots = vec![
        as_unit("pkg/A1.as", "A1", 40),
        Source::inline("pkg/Lib1.abc", mime::ABC, "PAYLOAD-1"),
        as_unit("pkg/A2.as", "A2", 40),
        Source::inline("pkg/Lib2.abc", mime::ABC, "PAYLOAD-2"),
        as_unit("pkg/A3.as", "A3", 40),
    ];
    assert_identity_and_firing("abc-race-factor1", 1, &roots);
}

#[test]
fn batch2_mxml_as_factor10_identical() {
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
    assert_identity_and_firing("mxml-as-factor10", 10, &roots);
}
