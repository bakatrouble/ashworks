//! Slice-3a parallel preprocess (FLEX-1) at `jobs=4`: batch1
//! `Preprocess` outcomes pinned absolutely (result, unit count,
//! first-error source order). Stage-level: `preprocess_batch`
//! per-source pattern over mixed good/broken sources.
//! (jobs=1-vs-jobs=4 equality asserts cut by FLEX-261.)

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn real_compilers() -> (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) {
    (
        AscAdapter::new().with_strict(false),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )
}

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<flex_ids::QName> = unit.deps.referenced.iter().copied().collect();
    referenced.sort_by_key(std::string::ToString::to_string);
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    (
        format!(
            "src={} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} diags={:?} ctx={:?} hist={:?} amb={:?} gen_text={:?}",
            unit.source_name,
            unit.defs.definitions().collect::<Vec<_>>(),
            unit.deps.list.clone(),
            unit.deps
                .list
                .iter()
                .map(|dep| dep.kind)
                .collect::<Vec<flex_ids::DepKinds>>(),
            unit.defs.defined_classes().collect::<Vec<_>>(),
            referenced,
            unit.deps.implements,
            unit.diags.clone(),
            attrs,
            unit.resolve_state.inheritance_history,
            unit.resolve_state.ambiguous,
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

fn compile_batch1(jobs: usize, specs: &[(&str, String)]) -> Outcome {
    let (asc, mxml, css, swc) = real_compilers();
    let config = CompileConfig {
        conservative: true,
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
        errors,
    }
}

fn good_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Alpha.as",
            "package pkg { public class Alpha { public var x:int; \
             public function run():int { return 1; } } }"
                .to_string(),
        ),
        (
            "pkg/Beta.as",
            "package pkg { public class Beta extends Alpha { \
             public var other:Alpha; public function go():Alpha { return other; } } }"
                .to_string(),
        ),
        (
            "pkg/Gamma.as",
            "package pkg { public class Gamma { public var a:Alpha; } }".to_string(),
        ),
        (
            "Zeta.as",
            "package { public class Zeta { public var z:String; } }".to_string(),
        ),
        (
            "pkg/Eta.as",
            "package pkg { public interface Eta { function act():void; } \
             public class EtaImpl implements Eta { public function act():void {} } }"
                .to_string(),
        ),
        (
            "pkg/Theta.as",
            "package pkg { public final class Theta extends Beta {} }".to_string(),
        ),
    ]
}

#[test]
fn batch1_preprocess_ok_at_jobs4() {
    let specs = good_specs();
    let outcome = compile_batch1(4, &specs);
    assert_eq!(
        outcome.result,
        "Ok",
        "compile: {}",
        outcome.errors.join("; ")
    );
    assert_eq!(outcome.units.len(), 6);
}

/// Two syntax-broken units: the first error in source order (the
/// earlier broken unit) must surface identically at jobs=4.
#[test]
fn batch1_preprocess_first_error_in_source_order() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 {} }".to_string(),
        ),
        (
            "pkg/Bad1.as",
            "package pkg { public class Bad1 { public function broken( { } }".to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 {} }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function alsoBroken( { } }".to_string(),
        ),
    ];
    let outcome = compile_batch1(4, &specs);
    assert!(outcome.result.starts_with("Err("), "{}", outcome.result);
    assert!(
        outcome.errors.iter().any(|e| e.contains("Bad1.as")),
        "first broken unit must be the reported one: {:?}",
        outcome.errors
    );
    // Phase completion (FLEX-74 slice 4): Java's preprocess phase
    // runs the whole window and returns false only at the end
    // (`CompilerAPI.java:2778-2790`), so the later broken unit's
    // errors record too — after the first unit's, which stays the
    // returned error. (Supersedes the slice-3 abort-semantics pin.)
    let bad1_at = outcome
        .errors
        .iter()
        .position(|e| e.contains("Bad1.as"))
        .expect("Bad1 recorded");
    let bad2_at = outcome
        .errors
        .iter()
        .position(|e| e.contains("Bad2.as"))
        .expect("Bad2 recorded after phase completion");
    assert!(
        bad1_at < bad2_at,
        "source order preserved: {:?}",
        outcome.errors
    );
}

/// Stage-isolated: `preprocess_batch` over mixed good/broken
/// sources — per-source pattern in input order.
#[test]
fn preprocess_batch_at_jobs4() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 {} }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { public class Bad { public function broken( { } }".to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 {".to_string(),
        ),
        (
            "pkg/Good3.as",
            "package pkg { public class Good3 { public function m():void { trace(1); } } }"
                .to_string(),
        ),
    ];
    let sources: Vec<Source> = specs
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);

    let refs: Vec<&Source> = sources.iter().collect();
    let batch = asc
        .preprocess_batch(&refs, 4)
        .expect("batch supported at jobs=4");
    assert_eq!(batch.len(), 5);
    // Per-source pattern in input order: good, broken, good, broken, good.
    let oks: Vec<bool> = batch.iter().map(Result::is_ok).collect();
    assert_eq!(
        oks,
        [true, false, true, false, true],
        "per-source pattern: {batch:?}"
    );

    // FLEX-253: singletons take the batch too.
    assert_eq!(
        asc.preprocess_batch(&refs[..1], 4)
            .expect("singleton batch supported")
            .len(),
        1
    );
}

fn big_source(class: &str, methods: usize) -> String {
    let mut text = format!("package big {{ public class {class} {{");
    {
        use std::fmt::Write as _;
        for i in 0..methods {
            let _ = write!(
                text,
                " public function m{i}(a{i}:int, b{i}:String):int {{ \
                 var local{i}:int = a{i} + {i}; return local{i}; }}"
            );
        }
    }
    text.push_str(" } }");
    text
}

#[test]
fn preprocess_batch_large_units_at_jobs4() {
    let owned: Vec<(String, String)> = (0..8)
        .map(|i| {
            (
                format!("big/Big{i}.as"),
                big_source(&format!("Big{i}"), 250),
            )
        })
        .collect();
    let sources: Vec<Source> = owned
        .iter()
        .map(|(name, text)| Source::inline(name.clone(), mime::AS, text.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);

    let refs: Vec<&Source> = sources.iter().collect();
    let batch = asc
        .preprocess_batch(&refs, 4)
        .expect("batch supported at jobs=4");
    assert_eq!(batch.len(), 8);
    assert!(
        batch.iter().all(Result::is_ok),
        "large units preprocess clean"
    );
}
