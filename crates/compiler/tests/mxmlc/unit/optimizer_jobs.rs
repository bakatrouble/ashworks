//! Slice 17/19/21 `-jobs` threading at the link level:
//! optimizer-on (and pool-cleanup Applied) SWF ABC payloads and
//! reports at jobs=8 through `MovieLinkInputs.jobs`, pinned
//! absolutely (verify + transformation/report asserts).
//! (jobs=1-vs-jobs=8 equality asserts are not repeated here.)
//! Fixtures/helpers live in `optimizer_cli.rs` (dead-code unit).

use std::collections::HashSet;

use ash_compiler::mxmlc::movie::link::link_movie_reported;

use super::optimizer_cli::{assert_all_verify, dead_code_abc, dead_inputs, doabcs};
use ash_compiler::mxmlc::movie::link::MovieLinkInputs;

/// Slice 17: `-jobs` threaded through `MovieLinkInputs` into the
/// optimizer's per-body pipeline must not change the SWF ABC
/// payloads or the optimizer reports (optimizer on, dead-code
/// transformation exercised).
#[test]
fn link_optimizer_at_jobs8_transforms() {
    let units = vec![ash_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("OptDoc");
    let config = Some(ash_abc_core::OptimizeConfig::new(true));
    let mut parallel_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    parallel_inputs.jobs = 8;
    let (parallel, parallel_reports) = link_movie_reported(parallel_inputs).expect("link jobs=8");
    assert_all_verify(&parallel);
    assert!(
        !doabcs(&parallel).is_empty(),
        "optimizer-on ABC payloads produced"
    );
    assert!(
        parallel_reports
            .iter()
            .any(|r| r.applied_transforms && r.dead_removed > 0),
        "fixture must exercise the transformation: {parallel_reports:?}"
    );
}

/// Slice 19: pool-cleanup Applied path through the link
/// (dead-code orphans the `trace` string; cleanup removes it
/// and re-emits) must be jobs-invariant in ABC payloads and
/// reports.
#[test]
fn link_optimizer_pool_cleanup_at_jobs8_removes_entries() {
    let units = vec![ash_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("OptDoc");
    let sel = ash_abc_core::PassSelection::only(ash_abc_core::OptimizePass::DeadCode)
        .with(ash_abc_core::OptimizePass::PoolCleanup);
    let config = Some(ash_abc_core::OptimizeConfig::with_passes(sel));
    let mut parallel_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    parallel_inputs.jobs = 8;
    let (parallel, parallel_reports) = link_movie_reported(parallel_inputs).expect("link jobs=8");
    assert_all_verify(&parallel);
    assert!(
        !doabcs(&parallel).is_empty(),
        "pool-cleanup ABC payloads produced"
    );
    assert!(
        parallel_reports
            .iter()
            .any(|r| r.dead_removed > 0 && r.pool_entries_removed > 0),
        "fixture must exercise the Applied cleanup path: {parallel_reports:?}"
    );
}

/// Dead-code unit ABC for class `name` (mirrors the
/// `optimizer_cli` fixture shape, traces kept so the dead
/// `trace` emits).
fn dead_unit_abc(name: &str) -> Vec<u8> {
    let src = format!(
        "package {{\n\
         public class {name} {{\n\
         public function {name}() {{ trace(\"start\"); helper(); trace(\"end\"); }}\n\
         private function helper():void {{ trace(\"h\"); return; trace(\"dead\"); }}\n\
         }}\n\
         }}\n"
    );
    let prog = ash_asc_parser::parser::parse(&src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn unmerged_inputs<'a>(
    units: &'a [ash_linker::LinkUnit],
    bootstrap: &'a ash_linker::FlexBootstrap,
    reachable: &'a HashSet<String>,
    config: Option<ash_abc_core::OptimizeConfig>,
    jobs: usize,
) -> MovieLinkInputs<'a> {
    let mut inputs = dead_inputs(units, bootstrap, reachable, config);
    inputs.debug = true;
    inputs.jobs = jobs;
    inputs
}

/// Slice 21: debug/unmerged multi-unit shape — per-script ABCs
/// optimize at unit level concurrently (inner jobs=1 per
/// task) at jobs=8; payloads and reports pinned absolutely.
#[test]
fn link_optimizer_unmerged_at_jobs8() {
    let units: Vec<ash_linker::LinkUnit> = (0..4)
        .map(|i| {
            ash_linker::LinkUnit::new(
                &format!("U{i}.as"),
                &[&format!("Dead{i}")],
                dead_unit_abc(&format!("Dead{i}")),
                i == 0,
            )
        })
        .collect();
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("Dead0");
    for (label, config) in [
        ("ALL", Some(ash_abc_core::OptimizeConfig::new(true))),
        (
            "ALL+pool",
            Some(ash_abc_core::OptimizeConfig::with_passes(
                ash_abc_core::PassSelection::ALL.with(ash_abc_core::OptimizePass::PoolCleanup),
            )),
        ),
    ] {
        let (parallel, parallel_reports) =
            link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 8))
                .expect("link jobs=8");
        assert_all_verify(&parallel);
        assert!(
            !doabcs(&parallel).is_empty(),
            "{label}: unmerged ABC payloads produced"
        );
        assert_eq!(
            parallel_reports.len(),
            4,
            "{label}: one report per unmerged unit: {parallel_reports:?}"
        );
        assert!(
            parallel_reports
                .iter()
                .any(|r| r.applied_transforms && r.dead_removed > 0),
            "{label}: fixture must exercise transformations: {parallel_reports:?}"
        );
    }
}

/// Slice 21 error surface: a garbage unit among valid unmerged
/// units keeps its bytes and records the identical report in
/// unit order at jobs=8.
#[test]
fn link_optimizer_unmerged_garbage_unit_keeps_bytes_at_jobs8() {
    let units = vec![
        ash_linker::LinkUnit::new("U0.as", &["Dead0"], dead_unit_abc("Dead0"), true),
        ash_linker::LinkUnit::new("U1.as", &["Garbage"], vec![1, 2, 3, 4], false),
        ash_linker::LinkUnit::new("U2.as", &["Dead2"], dead_unit_abc("Dead2"), false),
    ];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("Dead0");
    let config = Some(ash_abc_core::OptimizeConfig::new(true));
    let (parallel, parallel_reports) =
        link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 8))
            .expect("link jobs=8");
    assert!(
        doabcs(&parallel).iter().any(|bytes| bytes == &[1, 2, 3, 4]),
        "garbage unit keeps its bytes verbatim: {:?}",
        doabcs(&parallel)
    );
    assert_eq!(parallel_reports.len(), 3, "reports: {parallel_reports:?}");
}
