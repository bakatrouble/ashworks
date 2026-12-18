//! Per-body stage 3 pipeline (moved from `super::file` for the
//! layout cap, slice 17): passes per body with all-or-nothing
//! emit+verify fallback, then canonical encode.
//!
//! Slice 17 parallelizes the body loop at `jobs > 1` (the slice-15
//! pattern): each body's outcome is a pure function of the shared
//! pool/model, precomputed concurrently and replayed in body order
//! (aggregation, skip order/cap, first fatal error exactly as serial).
//! The serial loop is the pre-slice-17 path (`jobs <= 1`); slice 19
//! adds the pool-cleanup per-body helpers at the bottom, same pattern.

use crate::constant_pool::ConstantPool;
use crate::structured::{Abc, encode_abc};
use crate::verify::{
    MethodBody,
    tables::{Form, spec},
};

use super::analysis::validate;
use super::file::{apply_emitted, emit_verified};
use super::ir::{IrError, IrMethod};
use super::passes::{PassSelection, PassSkip, optimize_method_with};
use super::pool::{Family, PoolPlan};
use super::pool_apply::remap;
use super::pool_live::body_pool_family;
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
    pure_pops_removed: u32,
    const_folds: u32,
    const_branches: u32,
    skipped_bodies: u32,
    rejected: Option<String>,
}

impl BodyOutcome {
    fn unchanged(
        emitted: Result<MethodBody, IrError>,
        ran_passes: PassSelection,
        skips: Vec<PassSkip>,
        skipped_bodies: u32,
        rejected: Option<String>,
    ) -> Self {
        Self {
            emitted,
            ran_passes,
            skips,
            transformed: false,
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            pure_pops_removed: 0,
            const_folds: 0,
            const_branches: 0,
            skipped_bodies,
            rejected,
        }
    }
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
            let keep = |v: u32| if transformed { v } else { 0 };
            BodyOutcome {
                emitted,
                ran_passes: mstats.ran_passes,
                skips: mstats.skips,
                transformed,
                nops_removed: keep(mstats.nops_removed),
                jumps_threaded: keep(mstats.jumps_threaded),
                jumps_removed: keep(mstats.jumps_removed),
                dead_removed: keep(mstats.dead_removed),
                pure_pops_removed: keep(mstats.pure_pops_removed),
                const_folds: keep(mstats.const_folds),
                const_branches: keep(mstats.const_branches),
                skipped_bodies: u32::from(!transformed),
                rejected,
            }
        }
        Ok((_, mstats)) => BodyOutcome::unchanged(
            emit_verified(pool, abc, ir, i),
            mstats.ran_passes,
            mstats.skips,
            u32::from(mstats.passes_skipped > 0),
            None,
        ),
        Err(error) => BodyOutcome::unchanged(
            emit_verified(pool, abc, ir, i),
            PassSelection::NONE,
            Vec::new(),
            1,
            Some(error.to_string()),
        ),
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
            stats.pure_pops_removed = stats
                .pure_pops_removed
                .saturating_add(outcome.pure_pops_removed);
            stats.const_folds = stats.const_folds.saturating_add(outcome.const_folds);
            stats.const_branches = stats.const_branches.saturating_add(outcome.const_branches);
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
/// and pool-build failures), on one spawned worker (FLEX-253).
fn run_pipeline_serial(
    mut abc: Abc,
    irs: &[IrMethod],
    selection: PassSelection,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    // FLEX-253: the per-body serial loop runs on one spawned
    // worker (seq env == par env); encode stays on the caller
    // exactly as in `run_pipeline_parallel`.
    let (emitteds, stats) =
        crate::merge::run_on_worker(|| -> Result<(Vec<MethodBody>, OptimizeStats), IrError> {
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
                                    stats.transformed_bodies =
                                        stats.transformed_bodies.saturating_add(1);
                                    stats.nops_removed =
                                        stats.nops_removed.saturating_add(mstats.nops_removed);
                                    stats.jumps_threaded =
                                        stats.jumps_threaded.saturating_add(mstats.jumps_threaded);
                                    stats.jumps_removed =
                                        stats.jumps_removed.saturating_add(mstats.jumps_removed);
                                    stats.dead_removed =
                                        stats.dead_removed.saturating_add(mstats.dead_removed);
                                    stats.pure_pops_removed = stats
                                        .pure_pops_removed
                                        .saturating_add(mstats.pure_pops_removed);
                                    stats.const_folds =
                                        stats.const_folds.saturating_add(mstats.const_folds);
                                    stats.const_branches =
                                        stats.const_branches.saturating_add(mstats.const_branches);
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
            Ok((emitteds, stats))
        })?;
    finish_pipeline(&mut abc, emitteds, stats)
}

/// One body's remap (slice 19 parallel path): clone, remap
/// exception/instruction operands through `plan`, validate —
/// a pure function of the plan and this IR. Serial
/// [`pool_remap_irs_serial`] below applies the same steps in place.
fn remap_one_ir(plan: &PoolPlan, minor: u16, ir: &IrMethod) -> Result<IrMethod, IrError> {
    let mut ir = ir.clone();
    for e in &mut ir.exceptions {
        e.type_name = remap(plan, Family::Mn, e.type_name, "exception type")?;
        e.name = remap(plan, Family::Mn, e.name, "exception variable")?;
    }
    for ins in &mut ir.instrs {
        let family =
            body_pool_family(ins, minor).map_err(|reason| IrError::File(reason.to_string()))?;
        let Some(family) = family else { continue };
        if spec(ins.op).is_some_and(|sp| sp.form == Form::Debug) {
            if let Some(d) = &mut ins.debug {
                d.name = remap(plan, Family::Str, d.name, "debug name")?;
            }
        } else if let Some(first) = ins.operands.first_mut() {
            *first = remap(plan, family, *first, "code operand")?;
        }
    }
    validate(&ir)?;
    Ok(ir)
}

/// [`pool_remap_irs_serial`] with a worker cap (slice 19): bodies remap
/// concurrently at `jobs > 1`, collect in body order, and the
/// first error in body order surfaces exactly as serial;
/// `jobs <= 1`, singletons and pool-build failures take the
/// serial loop on one spawned worker (FLEX-253).
pub(super) fn pool_remap_irs_with_jobs(
    plan: &PoolPlan,
    minor: u16,
    irs: &[IrMethod],
    jobs: usize,
) -> Result<Vec<IrMethod>, IrError> {
    if jobs > 1
        && irs.len() > 1
        && let Some(pool) = crate::merge::cached_pool(jobs.min(irs.len()))
    {
        let results: Vec<Result<IrMethod, IrError>> = pool.install(|| {
            use rayon::prelude::*;
            irs.par_iter()
                .map(|ir| remap_one_ir(plan, minor, ir))
                .collect()
        });
        let mut out = Vec::with_capacity(results.len());
        for result in results {
            out.push(result?);
        }
        return Ok(out);
    }
    // FLEX-253: sequential remap on one spawned worker.
    if irs.is_empty() {
        return pool_remap_irs_serial(plan, minor, irs);
    }
    crate::merge::run_on_worker(|| pool_remap_irs_serial(plan, minor, irs))
}

fn pool_remap_irs_serial(
    plan: &PoolPlan,
    minor: u16,
    irs: &[IrMethod],
) -> Result<Vec<IrMethod>, IrError> {
    let mut new_irs = irs.to_vec();
    for ir in &mut new_irs {
        for e in &mut ir.exceptions {
            e.type_name = remap(plan, Family::Mn, e.type_name, "exception type")?;
            e.name = remap(plan, Family::Mn, e.name, "exception variable")?;
        }
        for ins in &mut ir.instrs {
            let family =
                body_pool_family(ins, minor).map_err(|reason| IrError::File(reason.to_string()))?;
            let Some(family) = family else { continue };
            if spec(ins.op).is_some_and(|sp| sp.form == Form::Debug) {
                if let Some(d) = &mut ins.debug {
                    d.name = remap(plan, Family::Str, d.name, "debug name")?;
                }
            } else if let Some(first) = ins.operands.first_mut() {
                *first = remap(plan, family, *first, "code operand")?;
            }
        }
        validate(ir)?;
    }
    Ok(new_irs)
}
