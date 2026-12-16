//! Slice-12 rung-(a) two-phase batch2 `Parse1` (FLEX-1):
//! Asc/MXML/CSS admit via driver-carried prepared payloads
//! (Asc stripped `Program`, MXML `Document`, CSS sheet).
//! Identity jobs=1 vs jobs=4 incl. slice-7 hazard and
//! slice-10 sibling schedules now through two-phase Asc
//! turns, per-adapter prepare/payload counting (fire at
//! jobs=4, never jobs=1), mixed all-adapter block, Asc
//! syntax-error abort identity, and a printed (unasserted)
//! Parse1 wall-clock note on a many-unit fixture.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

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

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

#[derive(Default)]
struct Counts {
    asc: Arc<Counters>,
    mxml: Arc<Counters>,
    css: Arc<Counters>,
    swc: Arc<Counters>,
}

fn wrap<T>(inner: T, counts: &Arc<Counters>) -> Counting
where
    T: SubCompiler + Send + Sync + 'static,
{
    Counting {
        inner: Box::new(inner),
        counts: Arc::clone(counts),
    }
}

fn compile_b2(jobs: usize, roots: Vec<Source>, counts: &Counts) -> Outcome {
    let asc = wrap(AscAdapter::new().with_strict(false), &counts.asc);
    let mxml = wrap(MxmlAdapter::new(), &counts.mxml);
    let css = wrap(CssAdapter::new(), &counts.css);
    let swc = wrap(SwcAdapter::new(), &counts.swc);
    let (fxg, i18n) = (FxgAdapter::new(), I18nAdapter::new());
    let config = CompileConfig {
        conservative: false,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, units, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&asc as &dyn SubCompiler, &mxml, &css, &swc, &fxg, &i18n],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let compiled = driver.compile(roots, &mut symbols, &mut pre);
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

fn assert_no_prepare(counts: &Counts, label: &str) {
    for (name, c) in [
        ("asc", &counts.asc),
        ("mxml", &counts.mxml),
        ("css", &counts.css),
        ("swc", &counts.swc),
    ] {
        assert_eq!(
            c.parse1_prep.load(Ordering::SeqCst),
            0,
            "{label}: {name} prepare must not fire at jobs=1"
        );
        assert_eq!(
            c.parse1_payload.load(Ordering::SeqCst),
            0,
            "{label}: {name} payload must not fire at jobs=1"
        );
    }
}

fn assert_fires(c: &Arc<Counters>, label: &str) {
    assert!(
        c.parse1_prep.load(Ordering::SeqCst) >= 1,
        "{label}: two-phase prepare must fire at jobs=4"
    );
    assert!(
        c.parse1_payload.load(Ordering::SeqCst) >= 1,
        "{label}: prepared payloads must transport at jobs=4"
    );
}

fn hazard_sibling_roots() -> Vec<Source> {
    vec![
        Source::inline(
            "pkg/Uses.as",
            mime::AS,
            "package pkg { public class Uses extends Worker {} }",
        ),
        Source::inline(
            "pkg/Worker.as",
            mime::AS,
            "package pkg { public class Worker {} }",
        ),
        Source::inline("Worker.as", mime::AS, "package { public class Worker {} }"),
        Source::inline(
            "pkg/Alpha.as",
            mime::AS,
            "package pkg { public class Alpha { public var x:int; } }",
        ),
        Source::inline(
            "pkg/Beta.as",
            mime::AS,
            "package pkg { import pkg.Alpha; public class Beta { \
             [ArrayElementType(\"pkg.Alpha\")] public var items:Array; \
             public var a:Alpha; } }",
        ),
    ]
}

fn assert_hazard_sibling_serial(outcome: &Outcome) {
    let uses = outcome
        .units
        .iter()
        .find(|(line, _)| line.starts_with("src=pkg/Uses.as"))
        .expect("Uses unit")
        .0
        .clone();
    assert!(
        uses.contains("pkg.Worker") && uses.contains("amb=[]"),
        "serial hazard promotion must hold: {uses}"
    );
    let beta = outcome
        .units
        .iter()
        .find(|(line, _)| line.starts_with("src=pkg/Beta.as"))
        .expect("Beta unit")
        .0
        .clone();
    assert!(
        beta.contains("\"pkg.Alpha\""),
        "serial sibling dependency must hold: {beta}"
    );
}

#[test]
fn asc_two_phase_batch2_identical_and_payload() {
    let counts = Counts::default();
    let serial = compile_b2(1, hazard_sibling_roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "asc");
    assert_hazard_sibling_serial(&serial);
    let parallel = compile_b2(4, hazard_sibling_roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert_fires(&counts.asc, "asc");
}

fn mxml_doc() -> &'static str {
    "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>"
}

#[test]
fn mxml_two_phase_batch2_identical_and_payload() {
    let roots = || {
        vec![
            Source::inline("App1.mxml", mime::MXML, mxml_doc()),
            Source::inline("App2.mxml", mime::MXML, mxml_doc()),
            Source::inline("App3.mxml", mime::MXML, mxml_doc()),
        ]
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "mxml");
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert_fires(&counts.mxml, "mxml");
}

#[test]
fn css_two_phase_batch2_identical_and_payload() {
    let roots = || {
        vec![
            Source::inline("a.css", mime::CSS, "Button { color: red; }"),
            Source::inline("b.css", mime::CSS, "global { color: blue; }"),
            Source::inline(
                "c.css",
                mime::CSS,
                "@namespace fx \"http://ns.adobe.com/mxml/2009\";\nfx|Button { color: red; }",
            ),
        ]
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "css");
    assert!(
        serial
            .units
            .iter()
            .any(|(line, _)| line.contains("Cannot resolve namespace qualified type")),
        "qualified-type tail diagnostic must fire serially: {:?}",
        serial.units
    );
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert_fires(&counts.css, "css");
}

#[test]
fn mixed_all_adapters_block_identical() {
    let roots = || {
        let mut v = hazard_sibling_roots();
        v.insert(2, Source::inline("pkg/Lib1.abc", mime::ABC, "PAYLOAD-ONE"));
        v.insert(3, Source::inline("pkg/Lib2.abc", mime::ABC, "PAYLOAD-TWO"));
        v.insert(4, Source::inline("App1.mxml", mime::MXML, mxml_doc()));
        v.insert(5, Source::inline("App2.mxml", mime::MXML, mxml_doc()));
        v.insert(
            6,
            Source::inline("Style.css", mime::CSS, "Button { color: red; }"),
        );
        v.insert(
            7,
            Source::inline("Style2.css", mime::CSS, "Label { color: blue; }"),
        );
        v
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "mixed-all");
    assert_hazard_sibling_serial(&serial);
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert_fires(&counts.asc, "mixed asc");
    assert_fires(&counts.mxml, "mixed mxml");
    assert_fires(&counts.css, "mixed css");
    assert!(
        counts.swc.parse1_prep.load(Ordering::SeqCst) >= 1,
        "mixed swc prepare must fire at jobs=4"
    );
}

/// Filename/class mismatch fails in parse1 prepare
/// (`check_class_filename`) — preprocess parses cleanly,
/// so the abort lands at the Parse1 replay turn.
#[test]
fn asc_parse1_error_first_in_target_order() {
    // `check_class_filename` only fires for file-backed
    // sources, so the mismatch unit is a real scratch file.
    let dir = std::env::temp_dir().join(format!("flex-twophase-a-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let mismatch_path = dir.join("Mismatch.as");
    std::fs::write(&mismatch_path, "package pkg { public class Different {} }")
        .expect("write mismatch fixture");
    let roots = || {
        vec![
            Source::inline(
                "pkg/Alpha.as",
                mime::AS,
                "package pkg { public class Alpha { public var x:int; } }",
            ),
            Source::file(mismatch_path.clone(), mime::AS),
            Source::inline("pkg/Lib1.abc", mime::ABC, "PAYLOAD-ONE"),
        ]
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    assert_no_prepare(&counts, "asc-error");
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert_fires(&counts.asc, "asc-error");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Timing note (printed, not asserted): batch2 wall delta
/// jobs=1 vs jobs=4 on a many-unit AS fixture, where the
/// Parse1 block is the whole wave.
#[test]
fn batch2_parse1_two_phase_timing_note() {
    let roots = || {
        (0..16)
            .map(|i| {
                Source::inline(
                    format!("pkg/U{i}.as"),
                    mime::AS,
                    format!(
                        "package pkg {{ /*{}*/ public class U{i} {{ public var v:int; }} }}",
                        "x".repeat(40)
                    ),
                )
            })
            .collect::<Vec<Source>>()
    };
    let counts = Counts::default();
    let t0 = Instant::now();
    let serial = compile_b2(1, roots(), &counts);
    let serial_elapsed = t0.elapsed();
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    let t0 = Instant::now();
    let parallel = compile_b2(4, roots(), &counts);
    let parallel_elapsed = t0.elapsed();
    eprintln!(
        "batch2 parse1 two-phase (16 AS units): jobs=1 {serial_elapsed:?} jobs=4 {parallel_elapsed:?}"
    );
    assert_same_outcome(&serial, &parallel);
    // Slice 13: second jobs=4 compile reuses process-wide
    // rayon pools (no per-call pool builds) — printed delta.
    let t0 = Instant::now();
    let parallel2 = compile_b2(4, roots(), &counts);
    eprintln!(
        "batch2 parse1 two-phase (16 AS units): jobs=4 again (pools warm) {:?}",
        t0.elapsed()
    );
    assert_same_outcome(&serial, &parallel2);
}
