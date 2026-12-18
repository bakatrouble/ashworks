//! Slice 17/19/21 `-jobs` threading identity at the link level:
//! optimizer-on (and pool-cleanup Applied) SWF ABC payloads and
//! reports are jobs-invariant through `MovieLinkInputs.jobs`.
//! Fixtures/helpers live in `optimizer_cli.rs` (dead-code unit).

use std::collections::HashSet;

use flex_sdk_cli::mxmlc::movie::link::link_movie_reported;

use super::optimizer_cli::{assert_all_verify, dead_code_abc, dead_inputs, doabcs};

/// Slice 17: `-jobs` threaded through `MovieLinkInputs` into the
/// optimizer's per-body pipeline must not change the SWF ABC
/// payloads or the optimizer reports (optimizer on, dead-code
/// transformation exercised).
#[test]
fn link_optimizer_jobs_parallel_matches_serial() {
    let units = vec![flex_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("OptDoc");
    let config = Some(abc::OptimizeConfig::new(true));
    let mut serial_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    serial_inputs.jobs = 1;
    let (serial, serial_reports) = link_movie_reported(serial_inputs).expect("link jobs=1");
    let mut parallel_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    parallel_inputs.jobs = 8;
    let (parallel, parallel_reports) = link_movie_reported(parallel_inputs).expect("link jobs=8");
    assert_all_verify(&parallel);
    assert_eq!(
        doabcs(&serial),
        doabcs(&parallel),
        "optimizer-on ABC payloads differ jobs=1 vs 8"
    );
    assert_eq!(
        serial_reports, parallel_reports,
        "optimizer reports differ jobs=1 vs 8"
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
fn link_optimizer_pool_cleanup_jobs_parallel_matches_serial() {
    let units = vec![flex_linker::LinkUnit::new(
        "OptDoc.as",
        &["OptDoc"],
        dead_code_abc(),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("OptDoc");
    let sel =
        abc::PassSelection::only(abc::OptimizePass::DeadCode).with(abc::OptimizePass::PoolCleanup);
    let config = Some(abc::OptimizeConfig::with_passes(sel));
    let mut serial_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    serial_inputs.jobs = 1;
    let (serial, serial_reports) = link_movie_reported(serial_inputs).expect("link jobs=1");
    let mut parallel_inputs = dead_inputs(&units, &bootstrap, &reachable, config);
    parallel_inputs.jobs = 8;
    let (parallel, parallel_reports) = link_movie_reported(parallel_inputs).expect("link jobs=8");
    assert_all_verify(&parallel);
    assert_eq!(
        doabcs(&serial),
        doabcs(&parallel),
        "pool-cleanup ABC payloads differ jobs=1 vs 8"
    );
    assert_eq!(
        serial_reports, parallel_reports,
        "pool-cleanup reports differ jobs=1 vs 8"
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
    let prog = asc_frontend::parser::parse(&src).expect("fixture must parse");
    let mut em = abc::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

fn unmerged_inputs<'a>(
    units: &'a [flex_linker::LinkUnit],
    bootstrap: &'a flex_linker::FlexBootstrap,
    reachable: &'a HashSet<String>,
    config: Option<abc::OptimizeConfig>,
    jobs: usize,
) -> flex_sdk_cli::mxmlc::movie::link::MovieLinkInputs<'a> {
    let mut inputs = dead_inputs(units, bootstrap, reachable, config);
    inputs.debug = true;
    inputs.jobs = jobs;
    inputs
}

/// Slice 21: debug/unmerged multi-unit shape — per-script ABCs
/// optimize at unit level concurrently (inner jobs=1 per
/// task); payloads and reports must match serial jobs=1.
#[test]
fn link_optimizer_unmerged_jobs_parallel_matches_serial() {
    let units: Vec<flex_linker::LinkUnit> = (0..4)
        .map(|i| {
            flex_linker::LinkUnit::new(
                &format!("U{i}.as"),
                &[&format!("Dead{i}")],
                dead_unit_abc(&format!("Dead{i}")),
                i == 0,
            )
        })
        .collect();
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("Dead0");
    for (label, config) in [
        ("ALL", Some(abc::OptimizeConfig::new(true))),
        (
            "ALL+pool",
            Some(abc::OptimizeConfig::with_passes(
                abc::PassSelection::ALL.with(abc::OptimizePass::PoolCleanup),
            )),
        ),
    ] {
        let (serial, serial_reports) =
            link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 1))
                .expect("link jobs=1");
        let (parallel, parallel_reports) =
            link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 8))
                .expect("link jobs=8");
        assert_all_verify(&parallel);
        assert_eq!(
            doabcs(&serial),
            doabcs(&parallel),
            "{label}: unmerged ABC payloads differ jobs=1 vs 8"
        );
        assert_eq!(
            serial_reports, parallel_reports,
            "{label}: unmerged reports differ jobs=1 vs 8"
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
fn link_optimizer_unmerged_garbage_unit_matches_serial() {
    let units = vec![
        flex_linker::LinkUnit::new("U0.as", &["Dead0"], dead_unit_abc("Dead0"), true),
        flex_linker::LinkUnit::new("U1.as", &["Garbage"], vec![1, 2, 3, 4], false),
        flex_linker::LinkUnit::new("U2.as", &["Dead2"], dead_unit_abc("Dead2"), false),
    ];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("Dead0");
    let config = Some(abc::OptimizeConfig::new(true));
    let (serial, serial_reports) =
        link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 1))
            .expect("link jobs=1");
    let (parallel, parallel_reports) =
        link_movie_reported(unmerged_inputs(&units, &bootstrap, &reachable, config, 8))
            .expect("link jobs=8");
    assert_eq!(
        doabcs(&serial),
        doabcs(&parallel),
        "garbage-unit ABC payloads differ jobs=1 vs 8"
    );
    assert_eq!(
        serial_reports, parallel_reports,
        "garbage-unit reports differ jobs=1 vs 8"
    );
    assert_eq!(parallel_reports.len(), 3, "reports: {parallel_reports:?}");
}
