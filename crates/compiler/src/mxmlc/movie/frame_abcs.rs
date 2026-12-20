//! Per-frame ABC export shapes: merged `frameN` blobs normally, unmerged
//! per-script `DoABC2`s in debug mode or with `-compiler.optimize=false`
//! (extracted from [`super::frames`]).

use std::collections::HashSet;

use ash_linker::FrameworkScript;

/// Stage 4: run one frame's ABC(s) through the explicit ABC
/// optimizer (`config` present only on an explicit request). In
/// merged mode only `data` exists; in debug/unmerged mode every
/// per-script ABC in `extra` is optimized too. Unsupported input
/// keeps the original bytes (the reported form falls back) and
/// records an `Unavailable` report — never partial bytes.
///
/// Stage 5b: `roots` is the movie-level tree-shaking root supply
/// for the frame's main (`data`) ABC. Per-script `extra` units
/// are never shaken standalone — another unit's references are
/// invisible to a single-unit analysis — so they always receive
/// the bounded multiple-units `NotClosed` supply (the other
/// selected passes still run on them).
pub(crate) fn optimize_frame_abcs(
    frame: &mut FrameAbcs,
    config: ash_abc_core::OptimizeConfig,
    roots: &ash_abc_core::TreeShakeRoots,
    reports: &mut Vec<ash_abc_core::OptimizeReport>,
) {
    let (bytes, report) = optimize_blob(&frame.data, config, roots, true);
    frame.data = bytes;
    if let Some(report) = report {
        reports.push(report);
    }
    let multi_unit = ash_abc_core::TreeShakeRoots::NotClosed(
        ash_abc_core::optimizer::reach::SKIP_NOT_CLOSED_MULTI_UNIT,
    );
    for (_, bytes) in &mut frame.extra {
        let (optimized, report) = optimize_blob(bytes, config, &multi_unit, false);
        *bytes = optimized;
        if let Some(report) = report {
            reports.push(report);
        }
    }
}

/// One ABC blob through the optimizer (slice 21): pure given
/// the blob bytes, config and root supply. Returns the bytes
/// to keep plus the report to record — `None` only for a
/// per-script `extra` blob the reported form rejected (kept
/// silently, exactly as the serial loop above always did);
/// a main blob always records a report (the constructed
/// `Unavailable` form on rejection).
fn optimize_blob(
    bytes: &[u8],
    config: ash_abc_core::OptimizeConfig,
    roots: &ash_abc_core::TreeShakeRoots,
    is_main: bool,
) -> (Vec<u8>, Option<ash_abc_core::OptimizeReport>) {
    match config.optimize_reported_with_roots(bytes, roots) {
        Ok(pair) => (pair.0, Some(pair.1)),
        Err(error) => {
            let report = ash_abc_core::OptimizeReport {
                requested: true,
                outcome: ash_abc_core::OptimizeOutcome::Unavailable,
                selected_passes: config.passes.names(),
                executed_passes: Vec::new(),
                skipped: vec![ash_abc_core::OptimizeSkip::UnsupportedInput {
                    reason: error.to_string(),
                }],
                applied_transforms: false,
                bodies: 0,
                transformed_bodies: 0,
                skipped_bodies: 0,
                nops_removed: 0,
                jumps_threaded: 0,
                jumps_removed: 0,
                dead_removed: 0,
                pure_pops_removed: 0,
                const_folds: 0,
                const_branches: 0,
                classes_removed: 0,
                methods_removed: 0,
                pool_entries_removed: 0,
                tree_shaking_blocked: Vec::new(),
                tree_shaking_roots: if config
                    .passes
                    .contains(ash_abc_core::OptimizePass::TreeShaking)
                {
                    match roots {
                        ash_abc_core::TreeShakeRoots::NotSelected => {
                            ash_abc_core::TreeShakeRoots::Unknown
                        }
                        other => other.clone(),
                    }
                } else {
                    ash_abc_core::TreeShakeRoots::NotSelected
                },
                bytes_in: bytes.len(),
                bytes_out: bytes.len(),
            };
            (bytes.to_vec(), is_main.then_some(report))
        }
    }
}

/// Run the stage 4/5b optimizer over every frame ABC in
/// loader/app/extra order, collecting reports in that order
/// (slice 21). Merged shapes take the exact serial-over-frames
/// path (inner per-body pool execution, slices 17–20). The
/// debug/unmerged shape — many small per-script blobs —
/// instead precomputes every blob concurrently at unit level
/// (inner optimizer jobs=1 per task, so pools never nest),
/// collects in frame order, and applies bytes/reports in
/// frame order: identical SWF and reports at every jobs
/// value. Every shape executes on the resolved pool
/// (`jobs == 1` = pool of one worker, never inline).
pub(crate) fn optimize_frames_jobs(
    loader: &mut Option<FrameAbcs>,
    merged: &mut FrameAbcs,
    extras: &mut [Option<FrameAbcs>],
    config: ash_abc_core::OptimizeConfig,
    jobs: usize,
    shake_roots: &ash_abc_core::TreeShakeRoots,
    reports: &mut Vec<ash_abc_core::OptimizeReport>,
) {
    let mut config = config;
    config.jobs = jobs;
    let unmerged = loader.as_ref().is_some_and(|f| !f.extra.is_empty())
        || !merged.extra.is_empty()
        || extras.iter().flatten().any(|f| !f.extra.is_empty());
    if unmerged {
        let multi_unit = ash_abc_core::TreeShakeRoots::NotClosed(
            ash_abc_core::optimizer::reach::SKIP_NOT_CLOSED_MULTI_UNIT,
        );
        let mut tasks: Vec<(&[u8], &ash_abc_core::TreeShakeRoots, bool)> = Vec::new();
        if let Some(frame) = loader.as_ref() {
            collect_tasks(frame, shake_roots, &multi_unit, &mut tasks);
        }
        collect_tasks(merged, shake_roots, &multi_unit, &mut tasks);
        for frame in extras.iter().flatten() {
            collect_tasks(frame, shake_roots, &multi_unit, &mut tasks);
        }
        if tasks.len() > 1 {
            let pool = cached_pool(crate::resolve_threads(jobs, tasks.len()));
            let mut task_config = config;
            task_config.jobs = 1;
            let outcomes: Vec<(Vec<u8>, Option<ash_abc_core::OptimizeReport>)> =
                pool.install(|| {
                    use rayon::prelude::*;
                    tasks
                        .par_iter()
                        .map(|&(bytes, roots, is_main)| {
                            optimize_blob(bytes, task_config, roots, is_main)
                        })
                        .collect()
                });
            let mut outcomes = outcomes.into_iter();
            if let Some(frame) = loader.as_mut() {
                apply_outcomes(frame, &mut outcomes, reports);
            }
            apply_outcomes(merged, &mut outcomes, reports);
            for frame in extras.iter_mut().flatten() {
                apply_outcomes(frame, &mut outcomes, reports);
            }
            return;
        }
    }
    // every other shape (merged, single-task) runs
    // its frame loop on the resolved pool, never inline.
    let pool = cached_pool(crate::resolve_threads(jobs, 1));
    pool.install(|| {
        if let Some(loader) = loader {
            optimize_frame_abcs(loader, config, shake_roots, reports);
        }
        optimize_frame_abcs(merged, config, shake_roots, reports);
        for extra in extras.iter_mut().flatten() {
            optimize_frame_abcs(extra, config, shake_roots, reports);
        }
    });
}

fn collect_tasks<'a>(
    frame: &'a FrameAbcs,
    shake_roots: &'a ash_abc_core::TreeShakeRoots,
    multi_unit: &'a ash_abc_core::TreeShakeRoots,
    tasks: &mut Vec<(&'a [u8], &'a ash_abc_core::TreeShakeRoots, bool)>,
) {
    tasks.push((&frame.data, shake_roots, true));
    for (_, bytes) in &frame.extra {
        tasks.push((bytes, multi_unit, false));
    }
}

fn apply_outcomes(
    frame: &mut FrameAbcs,
    outcomes: &mut std::vec::IntoIter<(Vec<u8>, Option<ash_abc_core::OptimizeReport>)>,
    reports: &mut Vec<ash_abc_core::OptimizeReport>,
) {
    if let Some((bytes, report)) = outcomes.next() {
        frame.data = bytes;
        if let Some(report) = report {
            reports.push(report);
        }
    }
    for (_, bytes) in &mut frame.extra {
        if let Some((optimized, report)) = outcomes.next() {
            *bytes = optimized;
            if let Some(report) = report {
                reports.push(report);
            }
        }
    }
}

/// Process-wide rayon pool cache (mirrors the abc merge cache,
/// slices 15/17): one pool per thread count for the movie
/// unit-level fan-out. Build failure panics immediately —
/// no retry, no fallback, no inline.
#[expect(
    clippy::expect_used,
    reason = "pool build failure is a hard internal error, never a retry or inline fallback"
)]
pub(crate) fn cached_pool(threads: usize) -> std::sync::Arc<rayon::ThreadPool> {
    use std::sync::{Arc, LazyLock, Mutex};
    static POOLS: LazyLock<Mutex<std::collections::HashMap<usize, Arc<rayon::ThreadPool>>>> =
        LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Arc::clone(pool);
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("thread pool build failed; refusing inline fallback"),
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    pool
}

/// Merge one frame's ABC refs (fallback stub on merge failure/empty).
/// `keep_metadata` is the movie's PostLink keep set (user
/// `-compiler.keep-as3-metadata` ∪ linked libraries' catalog lists).
/// The Encoder peephole runs only under `-compiler.optimize`
/// (reference `PostLink.merge` `enablePeepHole` gate): without it a
/// `callproperty; pop` statement call stays unrewritten instead of
/// collapsing to `callpropvoid`.
fn merge_refs(
    abc_refs: &[&[u8]],
    debug: bool,
    optimize: bool,
    jobs: usize,
    keep_metadata: &HashSet<String>,
) -> Vec<u8> {
    if abc_refs.is_empty() {
        return ash_linker::minimal_abc_bytes();
    }
    let options = ash_abc_core::MergeOptions {
        debug,
        keep_metadata: keep_metadata.clone(),
        peephole: optimize,
        jobs,
    };
    ash_abc_core::merge_abcs(abc_refs, &options).unwrap_or_else(|_| ash_linker::minimal_abc_bytes())
}

/// One frame's exported ABCs: the main `DoABC2` plus, for debug compiles
/// (which skip the PostLink merge), every script's own `DoABC2` under its
/// unit name.
pub(crate) struct FrameAbcs {
    pub name: String,
    pub data: Vec<u8>,
    pub extra: Vec<(String, Vec<u8>)>,
}

impl FrameAbcs {
    pub(crate) fn stub(name: &str) -> Self {
        Self {
            name: name.to_string(),
            data: ash_linker::minimal_abc_bytes(),
            extra: Vec::new(),
        }
    }
}

/// Resolve one frame's named refs into exported ABCs: merged under
/// `frame_name` normally, unmerged per-script in debug mode or with
/// `-compiler.optimize=false` (the reference PostLink merge is skipped
/// entirely without the optimizer; the peephole gate in `merge_refs`
/// is the only other consumer of the flag).
pub(crate) fn frame_abcs(
    refs: Vec<(String, &[u8])>,
    debug: bool,
    optimize: bool,
    jobs: usize,
    frame_name: &str,
    keep_metadata: &HashSet<String>,
) -> FrameAbcs {
    if refs.is_empty() {
        return FrameAbcs::stub(frame_name);
    }
    if debug || !optimize {
        let mut refs = refs.into_iter();
        if let Some((name, first)) = refs.next() {
            return FrameAbcs {
                name,
                data: first.to_vec(),
                extra: refs.map(|(n, b)| (n, b.to_vec())).collect(),
            };
        }
        return FrameAbcs::stub(frame_name);
    }
    let bytes: Vec<&[u8]> = refs.iter().map(|(_, b)| *b).collect();
    FrameAbcs {
        name: frame_name.to_string(),
        data: merge_refs(&bytes, debug, optimize, jobs, keep_metadata),
        extra: Vec::new(),
    }
}

/// Debug `DoABC2` name for a compiled unit: its first definition in
/// slash form (`mx/managers/SystemManager`), else the source stem.
pub(crate) fn unit_abc_name(unit: &ash_linker::LinkUnit) -> String {
    if let Some(def) = unit.definitions.first() {
        return def.replace(['.', ':'], "/");
    }
    let stem = unit.name.rsplit(['/', '\\']).next().unwrap_or(&unit.name);
    let stem = stem
        .strip_suffix(".as")
        .or_else(|| stem.strip_suffix(".mxml"))
        .unwrap_or(stem);
    stem.replace(['.', ':'], "/")
}

/// Merge each extra frame's claimed scripts (`None` = nothing new).
/// `frame_base` is the 1-based number of the first extra frame, so its
/// 0-based index for [`ash_linker::frame_abc_name`] is `frame_base - 1`.
pub(crate) fn merge_extra_frames(
    framework: &[FrameworkScript],
    claimed: &[Vec<usize>],
    debug: bool,
    optimize: bool,
    jobs: usize,
    frame_base: usize,
    keep_metadata: &HashSet<String>,
) -> Vec<Option<FrameAbcs>> {
    let mut extra_out = Vec::with_capacity(claimed.len());
    for (index, indices) in claimed.iter().enumerate() {
        if indices.is_empty() {
            extra_out.push(None);
        } else {
            let refs: Vec<(String, &[u8])> = indices
                .iter()
                .map(|&index| {
                    (
                        framework[index].script_name.clone(),
                        framework[index].abc.as_slice(),
                    )
                })
                .collect();
            extra_out.push(Some(frame_abcs(
                refs,
                debug,
                optimize,
                jobs,
                &ash_linker::frame_abc_name(frame_base + index - 1),
                keep_metadata,
            )));
        }
    }
    extra_out
}
