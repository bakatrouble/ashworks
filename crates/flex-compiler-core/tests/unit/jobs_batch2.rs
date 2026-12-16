//! Slice-7 batch2 runs (FLEX-1): contiguous same-stage runs in
//! `batch2` (`conservative=false`, the compc shape) reuse the
//! batch1 hooks identically jobs=1 vs jobs=4; `Parse1` stays
//! serial — proven by a schedule test showing grouped parse1
//! changes MultiName promotion outcomes.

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

fn compile_b2(
    jobs: usize,
    strict: bool,
    specs: &[(&str, String)],
    counts: &Arc<Counters>,
) -> Outcome {
    let counting = Counting {
        inner: Box::new(AscAdapter::new().with_strict(strict)),
        counts: Arc::clone(counts),
    };
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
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
            vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let roots: Vec<Source> = specs
            .iter()
            .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
            .collect();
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

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn multi_specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Gamma.as", "package pkg { import pkg.Alpha; public class Gamma { public var a:Alpha; } }".to_string()),
        ("pkg/Eta.as", "package pkg { public interface Eta { function act():void; } public class EtaImpl implements Eta { public function act():void {} } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
    ]
}

#[test]
fn batch2_runs_jobs1_vs_jobs4_identical_and_fire() {
    let specs = multi_specs();
    let counts = Arc::new(Counters::default());
    let serial = compile_b2(1, false, &specs, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    for c in [
        &counts.pre,
        &counts.parse2,
        &counts.analyze,
        &counts.post,
        &counts.prepare,
    ] {
        assert_eq!(c.load(Ordering::SeqCst), 0, "jobs=1 must stay serial");
    }
    let parallel = compile_b2(4, false, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
    for (label, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(c.load(Ordering::SeqCst) >= 1, "{label} run must fire");
    }
}

#[test]
fn batch2_syntax_error_determinism() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad1.as",
            "package pkg { public class Bad1 { public function broken( { } }".to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function alsoBroken( { } }".to_string(),
        ),
    ];
    let counts = Arc::new(Counters::default());
    let serial = compile_b2(1, false, &specs, &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = compile_b2(4, false, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn batch2_analyze_error_determinism() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { public class Bad { public function m():void { nosuchMethodXYZ(); } } }"
                .to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function m():void { alsoMissingQQQ(); } } }"
                .to_string(),
        ),
    ];
    let counts = Arc::new(Counters::default());
    let serial = compile_b2(1, true, &specs, &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = compile_b2(4, true, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
}

/// Mirror of `driver/resolve.rs::resolve_inheritance` promotion
/// (definitions registration + MultiName promotion), for the
/// schedule simulation below.
fn register_and_promote(units: &mut [CompilationUnit], symbols: &mut SymbolTable) {
    for unit in units.iter() {
        for definition in &unit.definitions.clone() {
            symbols.define(definition, &unit.source_name.clone());
        }
    }
    for unit in units.iter_mut() {
        if unit.resolve_state.inheritance.is_empty() {
            continue;
        }
        let pending = std::mem::take(&mut unit.resolve_state.inheritance);
        let mut remaining = Vec::new();
        let mut qnames = Vec::new();
        for multi in &pending {
            if let Some(qname) = symbols.is_multi_name_resolved(multi) {
                unit.resolve_state
                    .inheritance_history
                    .push((multi.clone(), qname.clone()));
                qnames.push(qname);
                continue;
            }
            let mut found: Option<String> = None;
            let mut ambiguous: Option<String> = None;
            for ns in &multi.namespaces {
                let Some(_src) = symbols.find_source_by_qname(ns, &multi.local) else {
                    continue;
                };
                let qname = multi.candidate_qname(ns);
                match &found {
                    None => found = Some(qname),
                    Some(first) if *first != qname => ambiguous = Some(qname),
                    Some(_) => {}
                }
                if ambiguous.is_some() {
                    break;
                }
            }
            match (found, ambiguous) {
                (Some(qname), None) => {
                    // `register_qname` would define an already-defined
                    // QName (first-wins no-op), so it is elided here.
                    symbols.register_multi_name(multi, &qname);
                    unit.resolve_state
                        .inheritance_history
                        .push((multi.clone(), qname.clone()));
                    qnames.push(qname);
                }
                (Some(first), Some(second)) => {
                    unit.resolve_state
                        .ambiguous
                        .push((multi.clone(), first, second));
                    remaining.push(multi.clone());
                }
                _ => remaining.push(multi.clone()),
            }
        }
        unit.resolve_state.inheritance = remaining;
        for qname in qnames {
            unit.add_dependency_kinded(qname, "i");
        }
    }
}

fn hazard_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Uses.as",
            "package pkg { public class Uses extends Worker {} }".to_string(),
        ),
        (
            "pkg/Worker.as",
            "package pkg { public class Worker {} }".to_string(),
        ),
        (
            "Worker.as",
            "package { public class Worker {} }".to_string(),
        ),
    ]
}

/// Slice-2 hazard, proven: grouping parse1s against one snapshot
/// changes MultiName promotion outcomes vs the serial
/// interleave (register+promote after each parse1). Hence
/// batch2 `Parse1` stays serial.
#[test]
fn parse1_grouping_changes_promotion_outcomes() {
    let specs = hazard_specs();
    let sources: Vec<Source> = specs
        .iter()
        .map(|(n, t)| Source::inline(*n, mime::AS, t.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);

    // Serial schedule: parse1, register+promote, parse1, ...
    let mut serial_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut serial_symbols = SymbolTable::default();
    for i in 0..sources.len() {
        asc.parse1(&sources[i], &mut serial_units[i], &mut serial_symbols)
            .expect("serial parse1");
        register_and_promote(&mut serial_units, &mut serial_symbols);
    }
    let uses_serial = &serial_units[0];
    assert!(
        uses_serial
            .resolve_state
            .inheritance_history
            .iter()
            .any(|(_, q)| q == "pkg.Worker"),
        "serial schedule must promote Uses extends Worker to pkg.Worker: {:?}",
        uses_serial.resolve_state.inheritance_history
    );
    assert!(uses_serial.resolve_state.ambiguous.is_empty());

    // Grouped schedule: parse1_batch against the empty snapshot,
    // one register+promote afterwards.
    let mut grouped_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut grouped_symbols = SymbolTable::default();
    let empty = SymbolTable::default();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(grouped_units.iter_mut()).collect();
    for result in asc
        .parse1_batch(&mut items, &empty, 4)
        .expect("batch parse1")
    {
        result.expect("grouped parse1");
    }
    drop(items);
    register_and_promote(&mut grouped_units, &mut grouped_symbols);
    let uses_grouped = &grouped_units[0];
    assert!(
        !uses_grouped.resolve_state.ambiguous.is_empty(),
        "grouped schedule must turn ambiguous (pkg.Worker + Worker): hist={:?}",
        uses_grouped.resolve_state.inheritance_history
    );
    assert!(
        !uses_grouped
            .resolve_state
            .inheritance_history
            .iter()
            .any(|(_, q)| q == "pkg.Worker"),
        "grouped schedule must not promote to pkg.Worker"
    );
}
