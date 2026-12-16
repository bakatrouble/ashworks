//! Slice 17/19 `-jobs` threading identity at the link level:
//! optimizer-on (and pool-cleanup Applied) SWF ABC payloads and
//! reports are jobs-invariant through `MovieLinkInputs.jobs`.
//! Fixtures/helpers live in `optimizer_cli.rs` (dead-code unit).

use std::collections::HashSet;

use mxmlc_cli::movie::link::link_movie_reported;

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
