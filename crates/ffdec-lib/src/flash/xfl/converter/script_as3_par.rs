// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel frame-script body rendering
//! (split from `script_as3` for the layout
//! gate; audit sub-phase): collected
//! frame method bodies render on a rayon pool
//! against a per-call owned snapshot of the
//! SWF-wide ABC set, with per-thread indexing
//! built once per call (thread-local cache
//! keyed by batch id — `AbcIndexing` is
//! `Rc`-bound and cannot cross threads).
//! Each body renders through the exact
//! sequential calls (fresh `ConvertData`/seen
//! sets, `__setTab_` filtering, triple-indent
//! writer), so outputs are identical to the
//! sequential loop in `script_as3`.

use crate::flash::abc::types::method_body::source::MethodBodySourceFullInputs;
use crate::flash::abc::types::method_body::to_source::{
    ConvertMethodBodyItemsInputs, ConvertMethodBodyItemsOutputs,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ash_abc_core::structured::{Abc, MethodBody};
use rayon::prelude::*;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::batch::build_decompile_pool;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;

use super::script_as3::is_set_tab_call;
use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::abc::types::method_body::method_body_source_full;
use crate::ir::lower::indent_lines;

/// One resolved frame-body job (frame index +
/// method index into the pack ABC).
#[derive(Debug, Clone, Copy)]
pub(super) struct FrameBodyJob {
    /// Absolute frame index (Java registration frame).
    pub(super) frame: i32,
    /// Frame method index (Java trait method).
    pub(super) method_index: u32,
}

/// Arguments for [`render_frame_body`].
pub(super) struct RenderFrameScriptsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub indexing: &'a AbcIndexing,
    pub body: &'a MethodBody,
    pub version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub heuristic_local_names: bool,
    pub deobfuscation_level: Option<DeobfuscationLevel>,
}

/// Renders one frame body (Java
/// `getFrameScriptsFromPack` per-body tail,
/// XFLConverter.java:4163-4195): convert,
/// drop `__setTab_`/`__setAcc_` calls, render
/// triple-indented. Shared by the sequential
/// loop and the parallel workers.
pub(super) fn render_frame_scripts(args: &RenderFrameScriptsInputs) -> String {
    let RenderFrameScriptsInputs {
        abc,
        indexing,
        body,
        version,
        script_index,
        class_index,
        heuristic_local_names,
        deobfuscation_level,
    } = *args;
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let used_deobfuscations: HashSet<String> = HashSet::new();
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    convert_data.heuristic_local_names = heuristic_local_names;
    convert_data.deobfuscation_mode = deobfuscation_level.map_or(0, |level| level.level());
    let mut items = convert_method_body_items(
        &[],
        false,
        0,
        Some(Vec::new()),
        &used_deobfuscations,
        &ConvertMethodBodyItemsInputs {
            abc,
            abc_index: indexing,
            body,
            swf_version: version,
            script_index,
            class_index,
            call_stack: vec![Rc::new(body.clone())],
            path: "??",
        },
        &mut ConvertMethodBodyItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods,
        },
    );
    items.stmts.retain(|item| !is_set_tab_call(item));
    let source = method_body_source_full(
        &seen_methods,
        &used_deobfuscations,
        heuristic_local_names,
        convert_data.deobfuscation_mode,
        &MethodBodySourceFullInputs {
            abc,
            body,
            converted: &items,
            swf_version: version,
            script_index,
            class_index,
            call_stack: vec![Rc::new(body.clone())],
            fully_qualified_names: &[],
            trait_convert_hooks: convert_data.trait_convert_hooks.clone(),
        },
    );
    indent_lines(&source, 3)
}

/// Per-thread worker state: snapshot pack ABC
/// plus the SWF-wide indexing built from the
/// same snapshot set.
struct WorkerCache {
    pack_abc: Rc<Abc>,
    indexing: Rc<AbcIndexing>,
}

static FRAME_BATCH_SEQ: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    /// Per-thread worker cache keyed by batch
    /// id (built once per worker per call from
    /// the shared snapshot; content-identical
    /// across workers — position-keyed lookups,
    /// same construction as the sequential
    /// `AbcIndexing` over the SWF ABC list).
    static WORKER_CACHE: RefCell<Option<(usize, Rc<WorkerCache>)>> =
        const { RefCell::new(None) };
}

fn worker_cache(batch_id: usize, shared: &[Abc], pack_pos: usize) -> Rc<WorkerCache> {
    WORKER_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((id, worker)) = slot.as_ref()
            && *id == batch_id
        {
            return worker.clone();
        }
        let rcs: Vec<Rc<Abc>> = shared.iter().map(|abc| Rc::new(abc.clone())).collect();
        let worker = Rc::new(WorkerCache {
            pack_abc: rcs[pack_pos].clone(),
            indexing: Rc::new(AbcIndexing::with_abcs(None, &rcs)),
        });
        *slot = Some((batch_id, worker.clone()));
        worker
    })
}

/// Read-only inputs of [`render_frame_bodies_parallel`].
pub(super) struct RenderFrameBodiesParallelInputs<'a> {
    pub jobs: &'a [FrameBodyJob],
    pub index_abcs: &'a [Rc<Abc>],
    pub pack_abc: &'a Abc,
    pub version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub threads: usize,
    pub heuristic_local_names: bool,
}

/// Renders all jobs in parallel, index-ordered
/// (one outcome slot per job; `None` only if a
/// pre-resolved body vanished from the snapshot,
/// which cannot happen for content-equal
/// snapshots). `index_abcs` is the SWF-wide
/// ABC list the sequential indexing was built
/// from; `pack_abc` positions into it by `Rc`
/// identity (the pack came from that list).
pub(super) fn render_frame_bodies_parallel(
    deobfuscation_level: Option<DeobfuscationLevel>,
    inputs: &RenderFrameBodiesParallelInputs<'_>,
) -> Vec<Option<String>> {
    let jobs = inputs.jobs;
    let index_abcs = inputs.index_abcs;
    let pack_abc = inputs.pack_abc;
    let version = inputs.version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let threads = inputs.threads;
    let heuristic_local_names = inputs.heuristic_local_names;

    let mut shared: Vec<Abc> = index_abcs.iter().map(|abc| abc.as_ref().clone()).collect();
    let pack_pos = if let Some(pos) = index_abcs.iter().position(|abc| abc.as_ref() == pack_abc) {
        pos
    } else {
        shared.push(pack_abc.clone());
        shared.len() - 1
    };
    let batch_id = FRAME_BATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    // Always pool-executed (`threads` workers,
    // 0 = pool default sizing, 1 = pool of one;
    // user direction 2026-12-18) — pool-build
    // failure panics immediately (see
    // `build_decompile_pool`).
    let pool = build_decompile_pool(threads);
    pool.install(|| {
        jobs.par_iter()
            .map(|job| {
                let worker = worker_cache(batch_id, &shared, pack_pos);
                render_frame_body_opt(&RenderFrameScriptsOptInputs {
                    pack_abc: &worker.pack_abc,
                    indexing: &worker.indexing,
                    job: *job,
                    version,
                    script_index,
                    class_index,
                    heuristic_local_names,
                    deobfuscation_level,
                })
            })
            .collect::<Vec<Option<String>>>()
    })
}

/// Arguments for [`render_frame_body_opt`].
struct RenderFrameScriptsOptInputs<'a1, 'a2> {
    pub pack_abc: &'a1 Rc<Abc>,
    pub indexing: &'a2 AbcIndexing,
    pub job: FrameBodyJob,
    pub version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub heuristic_local_names: bool,
    pub deobfuscation_level: Option<DeobfuscationLevel>,
}

fn render_frame_body_opt(args: &RenderFrameScriptsOptInputs<'_, '_>) -> Option<String> {
    let RenderFrameScriptsOptInputs {
        pack_abc,
        indexing,
        job,
        version,
        script_index,
        class_index,
        heuristic_local_names,
        deobfuscation_level,
    } = *args;
    let body = pack_abc
        .bodies
        .iter()
        .find(|body| body.method == job.method_index)?;
    Some(render_frame_scripts(&RenderFrameScriptsInputs {
        abc: pack_abc,
        indexing,
        body,
        version,
        script_index,
        class_index,
        heuristic_local_names,
        deobfuscation_level,
    }))
}
