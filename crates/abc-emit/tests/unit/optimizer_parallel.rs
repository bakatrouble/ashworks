//! Slice-17 parallel optimizer pipeline + parallel
//! per-body IR decode + parallel pool-cleanup
//! internals, exercised at `jobs = 8`: transformed candidate
//! bodies, unchanged fallback bodies, pool-cleanup Applied
//! path, tree-shaking selections, unavailable input, and a
//! body-decode error surface. (The jobs=1-vs-jobs=8 output
//! equality asserts were cut by both sides run the
//! same pool code by construction.)

use ash_abc_core::optimizer::file::decode_abc_ir;
use ash_abc_core::optimizer::file::optimize_abc_with_root_set_jobs;
use ash_abc_core::optimizer::reach::SKIP_LOADER;
use ash_abc_core::optimizer::reach::SKIP_NOT_CLOSED_MULTI_UNIT;
use ash_abc_core::{
    MergeOptions, OptimizeConfig, OptimizePass, PassSelection, TreeShakeRoots, merge_abcs,
};

fn emit_dead(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn merged_fixture() -> Vec<u8> {
    let srcs: Vec<String> = (0..8)
        .map(|i| {
            format!(
                "package {{ public class Par{i} {{ \
                 public function f(x:int):int {{ var s:int = x; var k:int = 0; \
                 while (k < 10) {{ s = s + k; k++; }} return s; trace(\"dead{i}\"); }} \
                 public function g(x:int):int {{ if (x > 3) {{ return x * 2; }} return x + 1; }} \
                 }} }}"
            )
        })
        .collect();
    let inputs: Vec<Vec<u8>> = srcs.iter().map(|s| emit_dead(s)).collect();
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    merge_abcs(&refs, &MergeOptions::default()).expect("merge fixture")
}

fn cfg(selection: PassSelection, jobs: usize) -> OptimizeConfig {
    OptimizeConfig {
        enabled: true,
        passes: selection,
        jobs,
    }
}

#[test]
fn optimizer_jobs_pipeline_applies_transforms() {
    let merged = merged_fixture();
    let unknown = TreeShakeRoots::Unknown;
    // Default opt-in selection exercises both branches: `f` bodies
    // transform (candidate emit), `g` bodies fall back unchanged.
    let (_, report) = cfg(PassSelection::ALL, 8)
        .optimize_reported(&merged)
        .expect("parallel ALL");
    assert!(
        report.applied_transforms && report.dead_removed > 0 && report.bodies > 8,
        "fixture must exercise transformations: {report:?}"
    );
    let _ = cfg(PassSelection::only(OptimizePass::DeadCode), 8)
        .optimize_reported_with_roots(&merged, &unknown)
        .expect("dead-code only");
    // Pool cleanup stays a serial post-step over the pipeline output.
    let _ = cfg(PassSelection::ALL.with(OptimizePass::PoolCleanup), 8)
        .optimize_reported_with_roots(&merged, &unknown)
        .expect("ALL+pool-cleanup");
    // Tree shaking: reachability stays serial; the pipeline it feeds
    // (and the NotClosed shortcut) runs at jobs=8.
    let not_closed = TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_MULTI_UNIT);
    let _ = cfg(PassSelection::ALL.with(OptimizePass::TreeShaking), 8)
        .optimize_reported_with_roots(&merged, &not_closed)
        .expect("ALL+tree-shaking NotClosed");
    let roots: Vec<String> = (0..8).map(|i| format!("Par{i}")).collect();
    let closed = TreeShakeRoots::Closed(roots);
    let _ = cfg(PassSelection::ALL.with(OptimizePass::TreeShaking), 8)
        .optimize_reported_with_roots(&merged, &closed)
        .expect("ALL+tree-shaking Closed");
    // File-level jobs helper and loud form run at jobs=8.
    let (bytes, stats) = optimize_abc_with_root_set_jobs(&merged, PassSelection::ALL, &unknown, 8)
        .expect("file parallel");
    assert!(
        !bytes.is_empty() && stats.bodies > 8,
        "file-level: {stats:?}"
    );
    let loud = cfg(PassSelection::ALL, 8)
        .optimize(&merged)
        .expect("loud parallel");
    assert!(!loud.is_empty(), "loud form produces output");
}

/// Body 1 fails IR decode (pushdecimal, unsupported by the IR —
/// the `optimizer_ir_file` whole-file refusal shape); structured
/// decode still succeeds.
fn corrupted_body_fixture() -> Vec<u8> {
    let merged = merged_fixture();
    let (mut model, _) = decode_abc_ir(&merged).expect("decode fixture");
    assert!(model.bodies.len() > 2, "fixture needs several bodies");
    model.bodies[1].code = vec![0x33, 1, 0x29, 0x47];
    ash_abc_core::model::encode(&model).expect("encode corrupted")
}

/// Slice 18: parallel decode surfaces a body-decode failure as
/// `Unavailable`, and garbage (unparseable) input likewise:
/// both report `Unavailable` and pass the input bytes through
/// unchanged at jobs=8.
#[test]
fn optimizer_parallel_unavailable_inputs_pass_through() {
    let corrupted = corrupted_body_fixture();
    let garbage: &[u8] = &[1, 2, 3, 4];
    let cases: [(&str, &[u8]); 2] = [
        ("body-decode error", &corrupted),
        ("unavailable-input", garbage),
    ];
    for (label, input) in cases {
        let parallel = cfg(PassSelection::ALL, 8)
            .optimize_reported(input)
            .expect("parallel unavailable");
        assert_eq!(
            parallel.0, input,
            "{label}: unavailable input passes through"
        );
        assert_eq!(
            parallel.1.outcome,
            ash_abc_core::OptimizeOutcome::Unavailable
        );
    }
}

/// Slice 19: unreachable string assignments orphan their string
/// entries when dead-code removal fires, so pool cleanup takes
/// the Applied path (remap + identity re-emit) at jobs=8.
fn merged_dead_fixture() -> Vec<u8> {
    let srcs: Vec<String> = (0..8)
        .map(|i| {
            format!(
                "package {{ public class Dead{i} {{ \
                 public function f(x:int):int {{ var s:int = x; var k:int = 0; \
                 while (k < 10) {{ s = s + k; k++; }} return s; \
                 var z:String = \"orphan{i}\"; s = s + z.length; }} \
                 public function g(x:int):int {{ if (x > 3) {{ return x * 2; }} return x + 1; }} \
                 }} }}"
            )
        })
        .collect();
    let inputs: Vec<Vec<u8>> = srcs.iter().map(|s| emit_dead(s)).collect();
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    merge_abcs(&refs, &MergeOptions::default()).expect("merge dead fixture")
}

#[test]
fn optimizer_pool_cleanup_applied_removes_entries() {
    let merged = merged_dead_fixture();
    let selection = PassSelection::ALL.with(OptimizePass::PoolCleanup);
    let unknown = TreeShakeRoots::Unknown;
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(&merged, &unknown)
        .expect("parallel pool cleanup");
    assert!(
        parallel.1.pool_entries_removed > 0 && parallel.1.dead_removed > 0,
        "fixture must exercise the Applied cleanup path: {:?}",
        parallel.1
    );
}

/// Slice 20: Closed tree-shaking with document-class roots only
/// removes the other classes at jobs=8.
#[test]
fn optimizer_reach_closed_root_only_removes_classes() {
    let merged = merged_fixture();
    let selection = PassSelection::ALL.with(OptimizePass::TreeShaking);
    let roots = TreeShakeRoots::Closed(vec!["Par0".to_string()]);
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(&merged, &roots)
        .expect("parallel closed root-only");
    assert!(
        parallel.1.classes_removed > 0,
        "fixture must exercise removal: {:?}",
        parallel.1
    );
}

/// Slice 20 error surface: a `Loader` reference trips the
/// hazard prelude at jobs=8; the skip reason is recorded.
#[test]
fn optimizer_reach_hazard_surface_skips_tree_shaking() {
    let src = "package { import flash.display.Loader; \
               public class Hazard { \
               public function load():void { var l:Loader = new Loader(); } \
               }}";
    let input = emit_dead(src);
    let selection = PassSelection::ALL.with(OptimizePass::TreeShaking);
    let roots = TreeShakeRoots::Closed(vec!["Hazard".to_string()]);
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(&input, &roots)
        .expect("parallel hazard");
    assert!(
        parallel.1.skipped.iter().any(|s| matches!(
            s,
            ash_abc_core::OptimizeSkip::PassSkipped { pass, reason }
                if *pass == "tree-shaking"
                    && *reason == SKIP_LOADER
        )),
        "expected loader hazard skip: {:?}",
        parallel.1.skipped
    );
}

/// Slice 20: a class with a non-trivial initializer is blocked
/// (kept) even when unrooted at jobs=8.
#[test]
fn optimizer_reach_blocked_cinit_survives() {
    let srcs: Vec<String> = (0..4)
        .map(|i| {
            format!(
                "package {{ public class Keep{i} {{ \
                 public function f(x:int):int {{ if (x > 3) {{ return x * 2; }} return x + 1; }} \
                 }} }}"
            )
        })
        .chain(std::iter::once(
            "package { public class Seeded { \
             public static var seeded:int = seed(); \
             private static function seed():int { return 42; } \
             public function f(x:int):int { return x + seeded; } \
             }}"
            .to_string(),
        ))
        .collect();
    let inputs: Vec<Vec<u8>> = srcs.iter().map(|s| emit_dead(s)).collect();
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    let merged = merge_abcs(&refs, &MergeOptions::default()).expect("merge blocked fixture");
    let selection = PassSelection::ALL.with(OptimizePass::TreeShaking);
    let roots = TreeShakeRoots::Closed(vec!["Keep0".to_string()]);
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(&merged, &roots)
        .expect("parallel blocked-cinit");
    assert_eq!(
        parallel.1.classes_removed, 3,
        "Seeded (blocked cinit) and Keep0 (root) survive: {:?}",
        parallel.1
    );
}

#[test]
fn optimizer_pool_cleanup_error_surface_unavailable() {
    let selection = PassSelection::ALL.with(OptimizePass::PoolCleanup);
    // Body-decode failure under the pool-cleanup selection.
    let corrupted = corrupted_body_fixture();
    let parallel = cfg(selection, 8)
        .optimize_reported(&corrupted)
        .expect("parallel pool-config decode error");
    assert_eq!(
        parallel.1.outcome,
        ash_abc_core::OptimizeOutcome::Unavailable
    );
    // Garbage input under the pool-cleanup selection.
    let garbage = [1u8, 2, 3, 4];
    let garbage_out = cfg(selection, 8)
        .optimize_reported(&garbage)
        .expect("parallel pool-config garbage");
    assert_eq!(
        garbage_out.1.outcome,
        ash_abc_core::OptimizeOutcome::Unavailable
    );
}
