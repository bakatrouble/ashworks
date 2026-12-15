//! Whole-file optimizer pipeline: structured decode → per-body IR
//! decode → (optional passes) → emit → verify → structured encode.
//!
//! `round_trip_abc` is the stage 1–2 identity transform (no passes):
//! its job is to prove decode→emit is semantically identical.
//! `optimize_abc` additionally runs the stage 3 passes per body.
//! Both are all-or-nothing per body: every emitted body is
//! re-verified with [`crate::verify::verify_body`] and re-decoded for
//! instruction-stream equality with the IR that produced it; a
//! transformed body whose emit/verify fails is discarded whole and
//! the pre-pass IR is emitted instead (and if that fails too, the
//! call is a loud bounded error, as at stage 1–2 — never partial or
//! invalid bytes).

use crate::constant_pool::ConstantPool;
use crate::structured::{Abc, MethodBody as StructuredBody, decode_abc, encode_abc};
use crate::verify::{ExceptionEntry, MethodBody, MethodInfo, verify_body};

use super::emit::emit_method_body;
use super::ir::{IrError, IrMethod, decode_method_body};
use super::passes::{PASS_POOL_CLEANUP, PASS_TREE_SHAKING, PassSelection, optimize_method_with};
use super::reach::{SKIP_CANDIDATE_REJECTED, ShakeDecision};
pub use super::report::OptimizeStats;
use super::report::TreeShakeRoots;
use super::selection::OptimizePass;

/// Cap on distinct skip reasons carried in one report (stage 4
/// bounded reporting; `skipped_bodies` still counts every body).
pub(in crate::optimizer) const MAX_REPORTED_SKIPS: usize = 32;

fn to_verify_body(b: &StructuredBody) -> MethodBody {
    MethodBody {
        method: b.method,
        max_stack: b.max_stack,
        max_registers: b.max_locals,
        scope_depth: b.init_scope_depth,
        max_scope: b.max_scope_depth,
        code: b.code.clone(),
        exceptions: b
            .exceptions
            .iter()
            .map(|e| ExceptionEntry {
                from: e.from_offset,
                to: e.to_offset,
                target: e.target_offset,
                type_name: e.type_name,
                name: e.variable_name,
            })
            .collect(),
    }
}

/// `1 + param_count` register floor for a method-table index.
fn local_floor(abc: &Abc, method: u32) -> Result<u32, IrError> {
    let m = abc
        .methods
        .get(method as usize)
        .ok_or_else(|| IrError::File(format!("body method {method} past method table")))?;
    Ok(1u32.saturating_add(u32::try_from(m.params.len()).unwrap_or(u32::MAX)))
}

/// Decode every body of one ABC file into IR (method-table order of
/// the file's body table preserved).
pub fn decode_abc_ir(bytes: &[u8]) -> Result<(Abc, Vec<IrMethod>), IrError> {
    let abc = decode_abc(bytes).map_err(|e| IrError::File(e.to_string()))?;
    let mut out = Vec::with_capacity(abc.bodies.len());
    for b in &abc.bodies {
        let floor = local_floor(&abc, b.method)?;
        out.push(decode_method_body(
            &abc.pool,
            abc.minor,
            floor,
            &to_verify_body(b),
        )?);
    }
    Ok((abc, out))
}

fn method_info(abc: &Abc, method: u32) -> Result<MethodInfo, IrError> {
    let m = abc
        .methods
        .get(method as usize)
        .ok_or_else(|| IrError::File(format!("method {method} past method table")))?;
    Ok(MethodInfo {
        return_type: m.return_type,
        param_count: u32::try_from(m.params.len()).unwrap_or(u32::MAX),
    })
}

/// Emit one IR body, verify it, and re-decode it: the emitted
/// instruction stream must equal `ir` exactly. Any failure is a
/// bounded error and yields no bytes for that body.
pub(super) fn emit_verified(
    pool: &ConstantPool,
    abc: &Abc,
    ir: &IrMethod,
    index: usize,
) -> Result<MethodBody, IrError> {
    let emitted = emit_method_body(pool, ir)?;
    let info = method_info(abc, ir.method)?;
    let method_count = u32::try_from(abc.methods.len()).unwrap_or(u32::MAX);
    let class_count = u32::try_from(abc.instances.len()).unwrap_or(u32::MAX);
    verify_body(pool, &info, &emitted, method_count, class_count)
        .map_err(|e| IrError::File(format!("body {index} failed post-emit verify: {e}")))?;
    let again = decode_method_body(pool, ir.minor, ir.local_floor, &emitted)
        .map_err(|e| IrError::File(format!("body {index} failed post-emit decode: {e}")))?;
    if !ir.same_instructions(&again) {
        return Err(IrError::File(format!(
            "body {index} instruction stream changed across decode->emit->decode"
        )));
    }
    Ok(emitted)
}

pub(super) fn apply_emitted(
    abc: &mut Abc,
    index: usize,
    emitted: MethodBody,
) -> Result<(), IrError> {
    let slot = abc
        .bodies
        .get_mut(index)
        .ok_or_else(|| IrError::File(format!("body {index} missing in structured model")))?;
    slot.max_stack = emitted.max_stack;
    slot.max_locals = emitted.max_registers;
    slot.max_scope_depth = emitted.max_scope;
    slot.code = emitted.code;
    slot.exceptions = emitted
        .exceptions
        .iter()
        .map(|e| crate::structured::Exception {
            from_offset: e.from,
            to_offset: e.to,
            target_offset: e.target,
            type_name: e.type_name,
            variable_name: e.name,
        })
        .collect();
    Ok(())
}

/// Identity round-trip of one ABC file through the IR. Returns the
/// re-encoded bytes; the structured model (pool, methods, metadata,
/// traits) is preserved, bodies are replaced by their emitted form.
pub fn round_trip_abc(bytes: &[u8]) -> Result<Vec<u8>, IrError> {
    let (mut abc, irs) = decode_abc_ir(bytes)?;
    let mut emitteds: Vec<MethodBody> = Vec::with_capacity(irs.len());
    {
        let pool: &ConstantPool = &abc.pool;
        for (i, ir) in irs.iter().enumerate() {
            emitteds.push(emit_verified(pool, &abc, ir, i)?);
        }
    }
    for (i, emitted) in emitteds.into_iter().enumerate() {
        apply_emitted(&mut abc, i, emitted)?;
    }
    encode_abc(&abc).map_err(|e| IrError::File(e.to_string()))
}

/// Stage 3 optimization of one ABC file: run the conservative passes
/// (`super::passes`) on each body, then emit+verify the best
/// candidate per body. A body whose transformed candidate fails
/// emit/verify falls back whole to its pre-pass IR (counted in
/// `skipped_bodies`, its pass counts discarded); a body no pass
/// changes is emitted identity-style. Structured decode/IR decode
/// failures and identity emit failures stay loud errors (the
/// stage 1–2 contract) — no bytes are returned in that case.
pub fn optimize_abc(bytes: &[u8]) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    optimize_abc_with(bytes, PassSelection::ALL)
}

/// Like [`optimize_abc`] with an explicit pass selection (stage 4):
/// only the selected passes run, per body. Tree shaking selected
/// through this helper has no closed-world roots and is therefore
/// always skipped with a recorded reason (see
/// [`optimize_abc_with_roots`]).
pub fn optimize_abc_with(
    bytes: &[u8],
    selection: PassSelection,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    optimize_abc_with_roots(bytes, selection, None)
}

/// [`optimize_abc_with`] plus stage 5 tree-shaking roots: class
/// names (`pkg.Name`, `pkg::Name`, or bare `Name`) the caller
/// proves reachable from outside the ABC (SWF `SymbolClass` /
/// `ExportAssets` bindings, document class, …). `None` means the
/// root set is unknown and tree shaking is skipped whole-file;
/// `Some(..)` is the caller's explicit closed-world assertion for
/// this ABC unit. A shaken candidate is emitted only after
/// whole-file verification; any failure falls back to the
/// unshaken pipeline result with a recorded skip reason.
pub fn optimize_abc_with_roots(
    bytes: &[u8],
    selection: PassSelection,
    roots: Option<&[String]>,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    let root_set = match roots {
        Some(names) => TreeShakeRoots::Closed(names.to_vec()),
        None => TreeShakeRoots::Unknown,
    };
    optimize_abc_with_root_set(bytes, selection, &root_set)
}

/// [`optimize_abc_with_roots`] with the stage 5b root-set supply:
/// `Closed(names)` is the caller's closed-world assertion,
/// `Unknown` keeps the stage 5 no-roots skip, and `NotClosed(reason)`
/// records the bounded movie-shape reason without running the
/// analysis at all (roots are never guessed for a provably open
/// movie). `NotSelected` as input is treated as `Unknown`. When
/// pool cleanup is selected it runs last, over the pipeline output
/// (see `super::pool`); a skip or rejection keeps those bytes.
pub fn optimize_abc_with_root_set(
    bytes: &[u8],
    selection: PassSelection,
    roots: &TreeShakeRoots,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    let (out, mut stats) = optimize_abc_inner(bytes, selection, roots)?;
    if !selection.contains(OptimizePass::PoolCleanup) {
        return Ok((out, stats));
    }
    match super::pool_apply::cleanup_output(&out) {
        super::pool_apply::PoolCleanupOutcome::Unchanged => {
            stats.ran_passes = stats.ran_passes.with(OptimizePass::PoolCleanup);
            Ok((out, stats))
        }
        super::pool_apply::PoolCleanupOutcome::Skipped(reason) => {
            stats.record_skip(super::OptimizeSkip::PassSkipped {
                pass: PASS_POOL_CLEANUP,
                reason,
            });
            Ok((out, stats))
        }
        super::pool_apply::PoolCleanupOutcome::Applied { bytes, removed } => {
            stats.pool_entries_removed = removed;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::PoolCleanup);
            Ok((bytes, stats))
        }
    }
}

fn optimize_abc_inner(
    bytes: &[u8],
    selection: PassSelection,
    roots: &TreeShakeRoots,
) -> Result<(Vec<u8>, OptimizeStats), IrError> {
    let (abc0, irs0) = decode_abc_ir(bytes)?;
    if !selection.contains(OptimizePass::TreeShaking) {
        let (out, mut stats) = run_pipeline(abc0, &irs0, selection)?;
        stats.tree_shaking_roots = TreeShakeRoots::NotSelected;
        return Ok((out, stats));
    }
    let effective = match roots {
        TreeShakeRoots::NotSelected => TreeShakeRoots::Unknown,
        other => other.clone(),
    };
    if let TreeShakeRoots::NotClosed(reason) = effective {
        let (out, mut stats) = run_pipeline(abc0, &irs0, selection)?;
        stats.tree_shaking_roots = TreeShakeRoots::NotClosed(reason);
        stats.record_skip(super::OptimizeSkip::PassSkipped {
            pass: PASS_TREE_SHAKING,
            reason,
        });
        return Ok((out, stats));
    }
    let analyze_roots: Option<&[String]> = match &effective {
        TreeShakeRoots::Closed(names) => Some(names),
        _ => None,
    };
    match super::reach::analyze(&abc0, &irs0, analyze_roots) {
        ShakeDecision::Skip(reason) => {
            let (out, mut stats) = run_pipeline(abc0, &irs0, selection)?;
            stats.tree_shaking_roots = effective;
            stats.record_skip(super::OptimizeSkip::PassSkipped {
                pass: PASS_TREE_SHAKING,
                reason,
            });
            Ok((out, stats))
        }
        ShakeDecision::Plan(plan) if plan.remove_classes.is_empty() => {
            let (out, mut stats) = run_pipeline(abc0, &irs0, selection)?;
            stats.tree_shaking_roots = effective;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::TreeShaking);
            Ok((out, stats))
        }
        ShakeDecision::Plan(plan) => {
            let shaken = super::treeshake::apply(&abc0, &irs0, &plan)
                .ok()
                .and_then(|applied| {
                    let (classes_removed, methods_removed) =
                        (applied.classes_removed, applied.methods_removed);
                    run_pipeline(applied.abc, &applied.irs, selection)
                        .ok()
                        .filter(|(out, _)| crate::verify::verify_abc(out).is_ok_and(|r| r.is_ok()))
                        .map(|(out, mut stats)| {
                            stats.classes_removed = classes_removed;
                            stats.methods_removed = methods_removed;
                            stats.tree_shaking_roots = effective.clone();
                            stats.ran_passes = stats.ran_passes.with(OptimizePass::TreeShaking);
                            (out, stats)
                        })
                });
            if let Some(pair) = shaken {
                return Ok(pair);
            }
            let (out, mut stats) = run_pipeline(abc0, &irs0, selection)?;
            stats.tree_shaking_roots = effective;
            stats.record_skip(super::OptimizeSkip::PassSkipped {
                pass: PASS_TREE_SHAKING,
                reason: SKIP_CANDIDATE_REJECTED,
            });
            Ok((out, stats))
        }
    }
}

/// Per-body stage 3 pipeline over an already-decoded model (the
/// stage 1–4 behavior, unchanged): passes per body with
/// all-or-nothing emit+verify fallback, then canonical encode.
fn run_pipeline(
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
    for (i, emitted) in emitteds.into_iter().enumerate() {
        apply_emitted(&mut abc, i, emitted)?;
    }
    let out = encode_abc(&abc).map_err(|e| IrError::File(e.to_string()))?;
    Ok((out, stats))
}
