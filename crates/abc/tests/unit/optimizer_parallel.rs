//! Slice-17 parallel optimizer pipeline + slice-18 parallel
//! per-body IR decode + slice-19 parallel pool-cleanup
//! internals: `OptimizeConfig.jobs > 1` precomputes per-body
//! decode/pass/remap/emit outcomes concurrently and must
//! produce byte- and report-identical output to `jobs = 1`
//! (transformed candidate bodies, unchanged fallback bodies,
//! pool-cleanup Unchanged and Applied paths, tree-shaking
//! selections, unavailable input, and a body-decode error
//! surfacing identically).

use std::time::Instant;

use abc::optimizer::file::optimize_abc_with_root_set_jobs;
use abc::{MergeOptions, OptimizeConfig, OptimizePass, PassSelection, TreeShakeRoots, merge_abcs};

fn emit_dead(src: &str) -> Vec<u8> {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let mut em = abc::Emitter::new();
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

fn assert_jobs_agree(merged: &[u8], selection: PassSelection, roots: &TreeShakeRoots, label: &str) {
    let serial = cfg(selection, 1)
        .optimize_reported_with_roots(merged, roots)
        .expect("serial optimize");
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(merged, roots)
        .expect("parallel optimize");
    assert_eq!(serial.0, parallel.0, "{label}: bytes differ jobs=1 vs 8");
    assert_eq!(serial.1, parallel.1, "{label}: reports differ jobs=1 vs 8");
    let zero = cfg(selection, 0)
        .optimize_reported_with_roots(merged, roots)
        .expect("jobs=0 optimize");
    assert_eq!(serial, zero, "{label}: jobs=0 must be the serial path");
}

#[test]
fn optimizer_jobs_parallel_matches_serial() {
    let merged = merged_fixture();
    let unknown = TreeShakeRoots::Unknown;
    // Default opt-in selection exercises both branches: `f` bodies
    // transform (candidate emit), `g` bodies fall back unchanged.
    assert_jobs_agree(&merged, PassSelection::ALL, &unknown, "ALL");
    let (_, report) = cfg(PassSelection::ALL, 1)
        .optimize_reported(&merged)
        .expect("serial ALL");
    assert!(
        report.applied_transforms && report.dead_removed > 0 && report.bodies > 8,
        "fixture must exercise transformations: {report:?}"
    );
    assert_jobs_agree(
        &merged,
        PassSelection::only(OptimizePass::DeadCode),
        &unknown,
        "dead-code only",
    );
    // Pool cleanup stays a serial post-step over the pipeline
    // output; its selection must still agree byte-for-byte.
    assert_jobs_agree(
        &merged,
        PassSelection::ALL.with(OptimizePass::PoolCleanup),
        &unknown,
        "ALL+pool-cleanup",
    );
    // Tree shaking: reachability stays serial; the pipeline it
    // feeds (and the NotClosed shortcut) must agree.
    let not_closed = TreeShakeRoots::NotClosed(abc::optimizer::reach::SKIP_NOT_CLOSED_MULTI_UNIT);
    assert_jobs_agree(
        &merged,
        PassSelection::ALL.with(OptimizePass::TreeShaking),
        &not_closed,
        "ALL+tree-shaking NotClosed",
    );
    let roots: Vec<String> = (0..8).map(|i| format!("Par{i}")).collect();
    let closed = TreeShakeRoots::Closed(roots);
    assert_jobs_agree(
        &merged,
        PassSelection::ALL.with(OptimizePass::TreeShaking),
        &closed,
        "ALL+tree-shaking Closed",
    );
    // File-level jobs helper: bytes and full stats agree.
    let (serial_bytes, serial_stats) =
        optimize_abc_with_root_set_jobs(&merged, PassSelection::ALL, &unknown, 1)
            .expect("file serial");
    let (parallel_bytes, parallel_stats) =
        optimize_abc_with_root_set_jobs(&merged, PassSelection::ALL, &unknown, 8)
            .expect("file parallel");
    assert_eq!(serial_bytes, parallel_bytes, "file-level bytes differ");
    assert_eq!(serial_stats, parallel_stats, "file-level stats differ");
    // Loud form agrees too.
    assert_eq!(
        cfg(PassSelection::ALL, 1)
            .optimize(&merged)
            .expect("loud serial"),
        cfg(PassSelection::ALL, 8)
            .optimize(&merged)
            .expect("loud parallel"),
        "loud optimize bytes differ"
    );
    let t = Instant::now();
    let _ = cfg(PassSelection::ALL, 1).optimize_reported(&merged);
    let serial_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let _ = cfg(PassSelection::ALL, 8).optimize_reported(&merged);
    let parallel_ms = t.elapsed().as_secs_f64() * 1e3;
    eprintln!(
        "optimizer_parallel timing (printed, not asserted): jobs=1 {serial_ms:.2}ms jobs=8 {parallel_ms:.2}ms"
    );
}

/// Body 1 fails IR decode (pushdecimal, unsupported by the IR —
/// the `optimizer_ir_file` whole-file refusal shape); structured
/// decode still succeeds.
fn corrupted_body_fixture() -> Vec<u8> {
    let merged = merged_fixture();
    let (mut model, _) = abc::optimizer::file::decode_abc_ir(&merged).expect("decode fixture");
    assert!(model.bodies.len() > 2, "fixture needs several bodies");
    model.bodies[1].code = vec![0x33, 1, 0x29, 0x47];
    abc::structured::encode_abc(&model).expect("encode corrupted")
}

/// Slice 18: parallel decode must surface the identical
/// outcome/report (first error in body order) as serial for a
/// body-decode failure.
#[test]
fn optimizer_decode_parallel_error_matches_serial() {
    let corrupted = corrupted_body_fixture();
    let serial = cfg(PassSelection::ALL, 1)
        .optimize_reported(&corrupted)
        .expect("serial decode error");
    let parallel = cfg(PassSelection::ALL, 8)
        .optimize_reported(&corrupted)
        .expect("parallel decode error");
    assert_eq!(
        serial, parallel,
        "body-decode error outcome differs jobs=1 vs 8"
    );
    assert_eq!(serial.0, corrupted, "unavailable input passes through");
    assert_eq!(serial.1.outcome, abc::OptimizeOutcome::Unavailable);
}

#[test]
fn optimizer_jobs_parallel_unavailable_input_matches_serial() {
    let garbage = [1u8, 2, 3, 4];
    let serial = cfg(PassSelection::ALL, 1)
        .optimize_reported(&garbage)
        .expect("serial unavailable");
    let parallel = cfg(PassSelection::ALL, 8)
        .optimize_reported(&garbage)
        .expect("parallel unavailable");
    assert_eq!(serial, parallel, "unavailable-input outcome differs");
    assert_eq!(serial.0, garbage);
    assert_eq!(serial.1.outcome, abc::OptimizeOutcome::Unavailable);
}

/// Slice 19: unreachable string assignments orphan their string
/// entries when dead-code removal fires, so pool cleanup takes
/// the Applied path (remap + identity re-emit). Parallel
/// cleanup internals must match serial bytes/reports exactly.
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
fn optimizer_pool_cleanup_parallel_applied_matches_serial() {
    let merged = merged_dead_fixture();
    let selection = PassSelection::ALL.with(OptimizePass::PoolCleanup);
    let unknown = TreeShakeRoots::Unknown;
    let serial = cfg(selection, 1)
        .optimize_reported_with_roots(&merged, &unknown)
        .expect("serial pool cleanup");
    assert!(
        serial.1.pool_entries_removed > 0 && serial.1.dead_removed > 0,
        "fixture must exercise the Applied cleanup path: {:?}",
        serial.1
    );
    assert_jobs_agree(&merged, selection, &unknown, "ALL+pool-cleanup applied");
}

/// Slice 20: Closed tree-shaking with document-class roots only
/// removes the other classes; the parallel fixpoint must reach
/// the identical plan/reports as serial at jobs=8.
#[test]
fn optimizer_reach_parallel_closed_root_only_matches_serial() {
    let merged = merged_fixture();
    let selection = PassSelection::ALL.with(OptimizePass::TreeShaking);
    let roots = TreeShakeRoots::Closed(vec!["Par0".to_string()]);
    let serial = cfg(selection, 1)
        .optimize_reported_with_roots(&merged, &roots)
        .expect("serial closed root-only");
    assert!(
        serial.1.classes_removed > 0,
        "fixture must exercise removal: {:?}",
        serial.1
    );
    assert_jobs_agree(
        &merged,
        selection,
        &roots,
        "ALL+tree-shaking Closed(root-only)",
    );
}

/// Slice 20 error surface: a `Loader` reference trips the
/// serial hazard prelude; the skip reason must match at jobs=8.
#[test]
fn optimizer_reach_parallel_hazard_surface_matches_serial() {
    let src = "package { import flash.display.Loader; \
               public class Hazard { \
               public function load():void { var l:Loader = new Loader(); } \
               }}";
    let input = emit_dead(src);
    let selection = PassSelection::ALL.with(OptimizePass::TreeShaking);
    let roots = TreeShakeRoots::Closed(vec!["Hazard".to_string()]);
    let serial = cfg(selection, 1)
        .optimize_reported_with_roots(&input, &roots)
        .expect("serial hazard");
    let parallel = cfg(selection, 8)
        .optimize_reported_with_roots(&input, &roots)
        .expect("parallel hazard");
    assert_eq!(serial, parallel, "hazard outcome differs jobs=1 vs 8");
    assert!(
        serial.1.skipped.iter().any(|s| matches!(
            s,
            abc::OptimizeSkip::PassSkipped { pass, reason }
                if *pass == "tree-shaking"
                    && *reason == abc::optimizer::reach::SKIP_LOADER
        )),
        "expected loader hazard skip: {:?}",
        serial.1.skipped
    );
}

/// Slice 20: a class with a non-trivial initializer is blocked
/// (kept) even when unrooted; parallel per-candidate phase and
/// fixpoint must agree with serial on the removal set.
#[test]
fn optimizer_reach_parallel_blocked_cinit_matches_serial() {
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
    let serial = cfg(selection, 1)
        .optimize_reported_with_roots(&merged, &roots)
        .expect("serial blocked-cinit");
    assert_eq!(
        serial.1.classes_removed, 3,
        "Seeded (blocked cinit) and Keep0 (root) survive: {:?}",
        serial.1
    );
    assert_jobs_agree(
        &merged,
        selection,
        &roots,
        "ALL+tree-shaking Closed(blocked-cinit)",
    );
}

#[test]
fn optimizer_pool_cleanup_parallel_error_surface_matches_serial() {
    let selection = PassSelection::ALL.with(OptimizePass::PoolCleanup);
    // Body-decode failure under the pool-cleanup selection.
    let corrupted = corrupted_body_fixture();
    let serial = cfg(selection, 1)
        .optimize_reported(&corrupted)
        .expect("serial pool-config decode error");
    let parallel = cfg(selection, 8)
        .optimize_reported(&corrupted)
        .expect("parallel pool-config decode error");
    assert_eq!(serial, parallel, "pool-config error outcome differs");
    assert_eq!(serial.1.outcome, abc::OptimizeOutcome::Unavailable);
    // Garbage input under the pool-cleanup selection.
    let garbage = [1u8, 2, 3, 4];
    let serial = cfg(selection, 1)
        .optimize_reported(&garbage)
        .expect("serial pool-config garbage");
    let parallel = cfg(selection, 8)
        .optimize_reported(&garbage)
        .expect("parallel pool-config garbage");
    assert_eq!(serial, parallel, "pool-config garbage outcome differs");
}
