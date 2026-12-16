//! Slice-11/12 two-phase batch2 `Parse1` (FLEX-1):
//! catalog-free parse1s prepare in parallel and replay
//! serially (scoped registration) at jobs=4; since slice
//! 12 Asc also admits via payload transport (prepare =
//! catalog-free parse, tail = catalog census), so the
//! slice-10 sibling case now matches serial under
//! two-phase. Identity jobs=1 vs jobs=4 incl. the slice-7
//! hazard schedule through the real driver, counting
//! proof (prepare fires at jobs=4, never jobs=1), and
//! first-error-in-target-order determinism.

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
    swc: Arc<Counters>,
    fxg: Arc<Counters>,
    i18n: Arc<Counters>,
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
    let swc = wrap(SwcAdapter::new(), &counts.swc);
    let fxg = wrap(FxgAdapter::new(), &counts.fxg);
    let i18n = wrap(
        I18nAdapter::with_locales(vec!["en_US".to_string(), "ja_JP".to_string()]),
        &counts.i18n,
    );
    let (mxml, css) = (MxmlAdapter::new(), CssAdapter::new());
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
            vec![&asc as &dyn SubCompiler, &swc, &fxg, &i18n, &mxml, &css],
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
        ("swc", &counts.swc),
        ("fxg", &counts.fxg),
        ("i18n", &counts.i18n),
    ] {
        assert_eq!(
            c.parse1_prep.load(Ordering::SeqCst),
            0,
            "{label}: {name} prepare must not fire at jobs=1"
        );
    }
}

fn abc(name: &str, payload: &str) -> Source {
    Source::inline(name, mime::ABC, payload)
}

/// Two-phase batch2 contract for one adapter group: serial
/// (jobs=1) and parallel (jobs=4) outcomes are identical, no
/// prepare fires at jobs=1, and this adapter's prepare fires at
/// jobs=4. `payload`, when set, additionally pins that the serial
/// units carry the fixture payload bytes verbatim.
fn assert_two_phase_identical_and_fires(
    label: &str,
    make_roots: impl Fn() -> Vec<Source>,
    counter: impl Fn(&Counts) -> &Arc<Counters>,
    payload: Option<&[u8]>,
) {
    let counts = Counts::default();
    let serial = compile_b2(1, make_roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, label);
    if let Some(payload) = payload {
        assert!(
            serial
                .units
                .iter()
                .any(|(_, bytes)| bytes == &Some(payload.to_vec())),
            "payload fixture not exercised: {:?}",
            serial.units
        );
    }
    let parallel = compile_b2(4, make_roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counter(&counts).parse1_prep.load(Ordering::SeqCst) >= 1,
        "{label} two-phase prepare must fire at jobs=4"
    );
}

#[test]
fn swc_and_fxg_two_phase_batch2_identical_and_fire() {
    assert_two_phase_identical_and_fires(
        "swc",
        || {
            vec![
                abc("pkg/Lib1.abc", "PAYLOAD-ONE"),
                abc("pkg/Lib2.abc", "PAYLOAD-TWO"),
                abc("pkg/Lib3.abc", "PAYLOAD-THREE"),
            ]
        },
        |counts| &counts.swc,
        Some(b"PAYLOAD-TWO"),
    );
    let fxg_text = |w: &str| {
        format!(
            "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"{w}\" viewHeight=\"80\"><Rect x=\"1\" y=\"2\" width=\"30\" height=\"40\"/></Graphic>"
        )
    };
    assert_two_phase_identical_and_fires(
        "fxg",
        || {
            vec![
                Source::inline("fxg/views/A.fxg", mime::FXG, fxg_text("100")),
                Source::inline("fxg/views/B.fxg", mime::FXG, fxg_text("200")),
                Source::inline("fxg/views/C.fxg", mime::FXG, fxg_text("300")),
            ]
        },
        |counts| &counts.fxg,
        None,
    );
}

#[test]
fn i18n_two_phase_batch2_identical_and_fires() {
    let roots = || {
        vec![
            Source::inline("core.properties", mime::PROPERTIES, "title=Hello\n"),
            Source::inline("msgs.properties", mime::PROPERTIES, "k=v\n"),
            Source::inline("errs.properties", mime::PROPERTIES, "oops=1\n"),
        ]
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "i18n");
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.i18n.parse1_prep.load(Ordering::SeqCst) >= 1,
        "i18n two-phase prepare must fire at jobs=4"
    );
}

/// Slice-7 hazard schedule + slice-10 sibling case through
/// the real batch2 driver, with a two-phase SWC group
/// interleaved in the same Parse1 block: Asc units keep
/// serial register-after-each-parse1 timing (Uses promotes
/// to pkg.Worker, never ambiguous; Beta records the
/// pkg.Alpha dependency), while SWC units prepare in
/// parallel around them without leaking registrations.
#[test]
fn mixed_hazard_and_sibling_batch2_identical() {
    let roots = || {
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
            abc("pkg/Lib1.abc", "PAYLOAD-ONE"),
            abc("pkg/Lib2.abc", "PAYLOAD-TWO"),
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
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_no_prepare(&counts, "mixed");
    let uses = serial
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
    let beta = serial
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
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.swc.parse1_prep.load(Ordering::SeqCst) >= 1,
        "swc two-phase prepare must fire in the mixed block"
    );
    assert!(
        counts.asc.parse1_prep.load(Ordering::SeqCst) >= 1,
        "Asc two-phase prepare must fire since slice 12 (rung a)"
    );
    assert!(
        counts.asc.parse1_payload.load(Ordering::SeqCst) >= 1,
        "Asc prepare must transport program payloads"
    );
}

/// First-error-in-target-order: a malformed FXG unit in
/// the middle of the eligible group fails parse1 at its
/// replay turn (FXG preprocess only loads text, so the
/// failure lands at Parse1 in both schedules); jobs=4 must
/// abort with the same result, driver errors, and
/// benchmark-mark prefix as jobs=1.
#[test]
fn two_phase_error_first_in_target_order() {
    let good = |w: &str| {
        format!(
            "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"{w}\" viewHeight=\"80\"><Rect x=\"1\" y=\"2\" width=\"30\" height=\"40\"/></Graphic>"
        )
    };
    let roots = || {
        vec![
            Source::inline("fxg/views/Good1.fxg", mime::FXG, good("100")),
            Source::inline(
                "fxg/views/Bad.fxg",
                mime::FXG,
                "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Rect bogusAttr=\"1\"/></Graphic>",
            ),
            Source::inline("fxg/views/Good2.fxg", mime::FXG, good("200")),
            Source::inline(
                "pkg/Alpha.as",
                mime::AS,
                "package pkg { public class Alpha { public var x:int; } }",
            ),
        ]
    };
    let counts = Counts::default();
    let serial = compile_b2(1, roots(), &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    assert_no_prepare(&counts, "error");
    let parallel = compile_b2(4, roots(), &counts);
    assert_same_outcome(&serial, &parallel);
    assert!(
        counts.fxg.parse1_prep.load(Ordering::SeqCst) >= 1,
        "fxg prepare group must have run at jobs=4"
    );
}
