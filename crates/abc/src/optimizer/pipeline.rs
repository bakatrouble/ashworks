//! Per-body stage 3 pipeline (moved from `super::file` for the
//! layout cap, slice 17): passes per body with all-or-nothing
//! emit+verify fallback, then canonical encode.
//!
//! Slice 17 parallelizes the body loop at `jobs > 1` (the slice-15
//! merge-remap pattern): after decode, each body's outcome —
//! pass fixpoint, candidate emit+verify, original-IR fallback
//! emit, and its stats delta — is a pure function of the shared
//! read-only pool/model, so bodies precompute concurrently on
//! the merge pool cache and are replayed strictly in body order
//! (stats aggregation, distinct-skip order/cap, and the first
//! fatal fallback error all replay exactly as serial). The
//! serial loop below is the pre-slice-17 code verbatim and is
//! the `jobs <= 1` (and pool-unavailable) path.

use crate::constant_pool::ConstantPool;
use crate::structured::{Abc, encode_abc};
use crate::verify::MethodBody;

use super::file::{apply_emitted, emit_verified};
use super::ir::{IrError, IrMethod};
use super::passes::{PassSelection, PassSkip, optimize_method_with};
use super::report::OptimizeStats;

/// One body's precomputed outcome (parallel path): the emitted
/// body (or the serial fatal fallback error) plus the stats
/// delta the serial loop would have recorded for this body, in
/// serial recording order.
struct BodyOutcome {
    emitted: Result<MethodBody, IrError>,
    ran_passes: PassSelection,
    skips: Vec<PassSkip>,
    transformed: bool,
    nops_removed: u32,
    jumps_threaded: u32,
    jumps_removed: u32,
    dead_removed: u32,
    skipped_bodies: u32,
    rejected: Option<String>,
}

/// Pure per-body work of the serial loop: same calls, same
/// fallback structure, no shared mutation.
fn pipeline_body(
    pool: &ConstantPool,
    abc: &Abc,
    ir: &IrMethod,
    i: usize,
    selection: PassSelection,
) -> BodyOutcome {
    match optimize_method_with(pool, ir, selection) {
        Ok((candidate, mstats)) if mstats.any_change() => {
            let (transformed, rejected, emitted) = match emit_verified(pool, abc, &candidate, i) {
                Ok(e) => (true, None, Ok(e)),
                Err(error) => (
                    false,
                    Some(error.to_string()),
                    emit_verified(pool, abc, ir, i),
                ),
            };
            BodyOutcome {
                emitted,
                ran_passes: mstats.ran_passes,
                skips: mstats.skips,
                transformed,
                nops_removed: if transformed { mstats.nops_removed } else { 0 },
                jumps_threaded: if transformed {
                    mstats.jumps_threaded
                } else {
                    0
                },
                jumps_removed: if transformed { mstats.jumps_removed } else { 0 },
                dead_removed: if transformed { mstats.dead_removed } else { 0 },
                skipped_bodies: u32::from(!transformed),
                rejected,
            }
        }
        Ok((_, mstats)) => BodyOutcome {
            emitted: emit_verified(pool, abc, ir, i),
            ran_passes: mstats.ran_passes,
            skips: mstats.skips,
            transformed: false,
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            skipped_bodies: u32::from(mstats.passes_skipped > 0),
            rejected: None,
        },
        Err(error) => BodyOutcome {
            emitted: emit_verified(pool, abc, ir, i),
            ran_passes: PassSelection::NONE,
            skips: Vec::new(),
            transformed: false,
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            skipped_bodies: 1,
            rejected: Some(error.to_string()),
        },
    }
}

/// Parallel pipeline: precompute outcomes concurrently, then
/// replay stats/emitted in body order.
fn run_pipeline_parallel(
    mut abc: Abc,
    irs: &[IrMethod],
    selection: PassSelection,
    pool: &rayon::ThreadPool,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    let outcomes: Vec<BodyOutcome> = pool.install(|| {
        use rayon::prelude::*;
        let pool_ref = &abc.pool;
        irs.par_iter()
            .enumerate()
            .map(|(i, ir)| pipeline_body(pool_ref, &abc, ir, i, selection))
            .collect()
    });
    let mut stats = OptimizeStats {
        bodies: u32::try_from(irs.len()).unwrap_or(u32::MAX),
        ..OptimizeStats::default()
    };
    let mut emitteds: Vec<MethodBody> = Vec::with_capacity(irs.len());
    for (i, outcome) in outcomes.into_iter().enumerate() {
        stats.ran_passes = stats.ran_passes.union(outcome.ran_passes);
        for skip in &outcome.skips {
            stats.record_skip(super::OptimizeSkip::PassSkipped {
                pass: skip.pass,
                reason: skip.reason,
            });
        }
        if outcome.transformed {
            stats.transformed_bodies = stats.transformed_bodies.saturating_add(1);
            stats.nops_removed = stats.nops_removed.saturating_add(outcome.nops_removed);
            stats.jumps_threaded = stats.jumps_threaded.saturating_add(outcome.jumps_threaded);
            stats.jumps_removed = stats.jumps_removed.saturating_add(outcome.jumps_removed);
            stats.dead_removed = stats.dead_removed.saturating_add(outcome.dead_removed);
        }
        stats.skipped_bodies = stats.skipped_bodies.saturating_add(outcome.skipped_bodies);
        if let Some(reason) = outcome.rejected {
            stats.record_skip(super::OptimizeSkip::CandidateRejected { body: i, reason });
        }
        // First fatal fallback error in body order, exactly as
        // serial (stats above are discarded with the error).
        emitteds.push(outcome.emitted?);
    }
    finish_pipeline(&mut abc, emitteds, stats)
}

fn finish_pipeline(
    abc: &mut Abc,
    emitteds: Vec<MethodBody>,
    stats: OptimizeStats,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    for (i, emitted) in emitteds.into_iter().enumerate() {
        apply_emitted(abc, i, emitted)?;
    }
    let out = encode_abc(abc).map_err(|e| IrError::File(e.to_string()))?;
    Ok((out, stats))
}

/// Per-body stage 3 pipeline over an already-decoded model (the
/// stage 1–4 behavior, unchanged): passes per body with
/// all-or-nothing emit+verify fallback, then canonical encode.
pub(super) fn run_pipeline(
    abc: Abc,
    irs: &[IrMethod],
    selection: PassSelection,
    jobs: usize,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    if jobs > 1
        && irs.len() > 1
        && let Some(pool) = crate::merge::cached_pool(jobs.min(irs.len()))
    {
        return run_pipeline_parallel(abc, irs, selection, &pool);
    }
    run_pipeline_serial(abc, irs, selection)
}

/// The exact pre-slice-17 serial loop (`jobs <= 1`, singletons,
/// and pool-build failures).
fn run_pipeline_serial(
    mut abc: Abc,
    irs: &[IrMethod],
    selection: PassSelection,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    let mut stats = OptimizeStats {
        bodies: u32::try_from(irs.len()).unwrap_or(u32::MAX),
        ..OptimizeStats::default()
    };
    let mut emitteds: Vec<MethodBody> = Vec::with_capacity(irs.len());
    {
        let pool: &ConstantPool = &abc.pool;
        for (i, ir) in irs.iter().enumerate() {
            let mut emitted: Option<MethodBody> = None;
            match optimize_method_with(pool, ir, selection) {
                Ok((candidate, mstats)) if mstats.any_change() => {
                    stats.ran_passes = stats.ran_passes.union(mstats.ran_passes);
                    for skip in &mstats.skips {
                        stats.record_skip(super::OptimizeSkip::PassSkipped {
                            pass: skip.pass,
                            reason: skip.reason,
                        });
                    }
                    match emit_verified(pool, &abc, &candidate, i) {
                        Ok(e) => {
                            stats.transformed_bodies = stats.transformed_bodies.saturating_add(1);
                            stats.nops_removed =
                                stats.nops_removed.saturating_add(mstats.nops_removed);
                            stats.jumps_threaded =
                                stats.jumps_threaded.saturating_add(mstats.jumps_threaded);
                            stats.jumps_removed =
                                stats.jumps_removed.saturating_add(mstats.jumps_removed);
                            stats.dead_removed =
                                stats.dead_removed.saturating_add(mstats.dead_removed);
                            emitted = Some(e);
                        }
                        Err(error) => {
                            stats.skipped_bodies = stats.skipped_bodies.saturating_add(1);
                            stats.record_skip(super::OptimizeSkip::CandidateRejected {
                                body: i,
                                reason: error.to_string(),
                            });
                        }
                    }
                }
                Ok((_, mstats)) => {
                    stats.ran_passes = stats.ran_passes.union(mstats.ran_passes);
                    for skip in &mstats.skips {
                        stats.record_skip(super::OptimizeSkip::PassSkipped {
                            pass: skip.pass,
                            reason: skip.reason,
                        });
                    }
                    if mstats.passes_skipped > 0 {
                        stats.skipped_bodies = stats.skipped_bodies.saturating_add(1);
                    }
                }
                Err(error) => {
                    stats.skipped_bodies = stats.skipped_bodies.saturating_add(1);
                    stats.record_skip(super::OptimizeSkip::CandidateRejected {
                        body: i,
                        reason: error.to_string(),
                    });
                }
            }
            let emitted = match emitted {
                Some(e) => e,
                None => emit_verified(pool, &abc, ir, i)?,
            };
            emitteds.push(emitted);
        }
    }
    finish_pipeline(&mut abc, emitteds, stats)
}
