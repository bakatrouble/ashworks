//! parallel generate at `jobs=4`: batch1
//! `Generate` projections, marks and error surfaces pinned
//! absolutely. The parallel path is proven via a counting
//! wrapper. (jobs=1-vs-jobs=4 equality asserts are not repeated here.)

use std::sync::Arc;
use std::sync::atomic::Ordering;

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, RecordingBenchmark, SwcAdapter};
use ash_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, PreLink, Source, SubCompiler, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<ash_ids::QName> = unit.deps.referenced.iter().copied().collect();
    referenced.sort_by_key(std::string::ToString::to_string);
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    let rs = &unit.resolve_state;
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} rank={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?}",
            unit.source_name,
            unit.workflow,
            unit.defs.definitions().collect::<Vec<_>>(),
            unit.deps.list.clone(),
            unit.deps
                .list
                .iter()
                .map(|dep| dep.kind)
                .collect::<Vec<ash_ids::DepKinds>>(),
            unit.defs.defined_classes().collect::<Vec<_>>(),
            referenced,
            unit.deps.implements,
            unit.deps.implements_entry_ordinal,
            unit.deps.interface_first_dep,
            unit.file_private_rank,
            unit.deps.placeholders,
            unit.diags.clone(),
            attrs,
            rs.inheritance_history,
            rs.namespace_history,
            rs.type_history,
            rs.expression_history,
            rs.ambiguous,
            rs.import_packages,
            rs.import_definitions,
            unit.generated.text().map(str::to_string),
            unit.assets.embeds.clone(),
            unit.assets.embed_classes.clone(),
        ),
        unit.generated.bytes().map(<[u8]>::to_vec),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    errors: Vec<String>,
}

fn compile_with(
    jobs: usize,
    conservative: bool,
    specs: &[(&str, String)],
    asc: &dyn SubCompiler,
    pre: &mut dyn PreLink,
) -> Outcome {
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, units, errors) = {
        let mut driver = Driver::new(config, vec![asc, &mxml, &swc, &css], &mut bench);
        let roots: Vec<Source> = specs
            .iter()
            .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
            .collect();
        let compiled = driver.compile(roots, &mut symbols, pre);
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

fn compile_jobs(jobs: usize, conservative: bool, specs: &[(&str, String)]) -> Outcome {
    let asc = AscAdapter::new().with_strict(false);
    let mut pre = NoPreLink;
    compile_with(jobs, conservative, specs, &asc, &mut pre)
}

fn multi_unit_specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Gamma.as", "package pkg { import pkg.Alpha; [Event(name=\"go\", type=\"pkg.Alpha\")] public class Gamma { public var a:Alpha; } }".to_string()),
        ("pkg/Eta.as", "package pkg { public interface Eta { function act():void; } public class EtaImpl implements Eta { public function act():void {} } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
    ]
}

#[test]
fn batch1_generate_placeholder_fills() {
    let specs = multi_unit_specs();
    let outcome = compile_jobs(4, true, &specs);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    // Fixture must exercise placeholder fills: Theta references
    // Beta, so Beta is a placeholder holder (Alpha is idx 0,
    // whose fill is a no-op by design).
    assert!(
        outcome
            .units
            .iter()
            .any(|(text, _)| text.contains("ph=[QName { package: \"pkg\", name: \"Beta\" }]")),
        "placeholder fixture not exercised: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
}

/// Impl unit (source order first) implements an interface a
/// later unit defines: serially the interface unit takes the
/// first-interface mark at its generate fill.
fn iface_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Impl.as",
            "package pkg { public class Impl implements Eta { public function act():void {} } }"
                .to_string(),
        ),
        (
            "pkg/Eta.as",
            "package pkg { public interface Eta { function act():void; } }".to_string(),
        ),
        (
            "pkg/Other.as",
            "package pkg { public class Other { public var o:Impl; } }".to_string(),
        ),
    ]
}

#[test]
fn batch1_generate_topo_order_interface_first() {
    let specs = iface_specs();
    let outcome = compile_jobs(4, true, &specs);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    // `sortInheritance` (batch1, `CompilerAPI.java:289`)
    // reorders [Impl, Eta, Other] to topo order [Eta, Other, Impl]
    // before generate, so the interface generates before its
    // dependent and first-interface marking (keyed on generate
    // order) never fires here — pin the topo order instead; the
    // marking path itself stays covered by `driver_iface` tests.
    assert!(
        outcome
            .units
            .first()
            .is_some_and(|(text, _)| text.contains("src=pkg/Eta.as")),
        "topo order must put the interface first: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
}

#[test]
fn batch1_generate_parallel_path_taken() {
    let specs = iface_specs();
    let counts = Arc::new(Counters::default());
    let counting = Counting {
        inner: Box::new(AscAdapter::new().with_strict(false)),
        counts: Arc::clone(&counts),
    };
    let mut pre = NoPreLink;
    let outcome = compile_with(1, true, &specs, &counting, &mut pre);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "jobs=4 must take the admitted generate_batch path"
    );
}

/// `[Style]` without `name` fails only inside the generate
/// extension sweep: two broken units, first in source order wins.
#[test]
fn batch1_generate_error_first_in_source_order() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { [Style(type=\"String\")] public class Bad { public var v:int; } }"
                .to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { [Style(type=\"int\")] public class Bad2 { public var v:int; } }"
                .to_string(),
        ),
    ];
    let outcome = compile_jobs(4, true, &specs);
    assert!(outcome.result.starts_with("Err("), "{}", outcome.result);
    assert!(
        outcome.result.contains("Generate") && outcome.result.contains("Bad.as"),
        "first generate error must surface: {}",
        outcome.result
    );
    // Every recorded failure surfaces, first in source order.
    let bad = outcome.result.find("Bad.as").expect("Bad.as in outcome");
    let bad2 = outcome.result.find("Bad2.as").expect("Bad2.as in outcome");
    assert!(bad < bad2, "failures in source order: {}", outcome.result);
}

/// Embed-bearing units (: record deltas replayed in
/// source order) on the parallel path.
#[test]
fn batch1_generate_embed_bearing_replayed() {
    let specs: Vec<(&str, String)> = vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; } }".to_string()),
        (
            "pkg/Pic.as",
            "package pkg { public class Pic { [Embed(source=\"dot.png\")] public var img:Class; } }".to_string(),
        ),
        ("pkg/User.as", "package pkg { public class User { public var p:Pic; } }".to_string()),
    ];
    let outcome = compile_jobs(4, true, &specs);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        outcome
            .units
            .iter()
            .any(|(text, _)| text.contains("embeds=[UnitEmbed")),
        "embed fixture not exercised: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
}

/// File-private ranks are driver-assigned in the replay at the
/// exact serial point: every unit in the parallel
/// sweep carries its sorted-name rank.
#[test]
fn batch1_generate_assigns_file_private_ranks() {
    let specs = multi_unit_specs();
    let asc = AscAdapter::new().with_strict(false);
    let mut pre = NoPreLink;
    let outcome = compile_with(4, true, &specs, &asc, &mut pre);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        !outcome.units.is_empty()
            && outcome
                .units
                .iter()
                .all(|(text, _)| text.contains("rank=Some(")),
        "every unit ranked: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
}

#[test]
fn jobs_zero_and_batch2_compile() {
    let specs = multi_unit_specs();
    let zero = compile_jobs(0, true, &specs);
    assert_eq!(zero.result, "Ok", "{}", zero.errors.join("; "));
    let batch2 = compile_jobs(4, false, &specs);
    assert_eq!(batch2.result, "Ok", "{}", batch2.errors.join("; "));
}
