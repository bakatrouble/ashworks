// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sequential settings-carrying pack renders
//! (split from `batch_settings` for the
//! file-size cap): pool-of-1 execution per call
//! (user direction 2026-12-18), never inline on
//! the caller thread, so seq/par are
//! environment-identical by construction.

use std::rc::Rc;

use abc::structured::Abc;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::method_body::batch::build_decompile_pool;

use super::ScriptPack;
use super::batch::BatchPackOutcome;
use super::batch_settings::{
    BatchPackSettings, SettingsSnapshot, render_one_with, snapshot_settings,
    snapshot_settings_indexed,
};

/// One sequential render pass over a settings
/// snapshot (shared index built once, packs in
/// order), executed on the pool-of-1 worker.
fn render_sequential_settings(
    snaps: &[SettingsSnapshot],
    shared: &[Abc],
    settings: &BatchPackSettings,
    swf_version: i32,
) -> Vec<BatchPackOutcome> {
    let rcs: Vec<Rc<Abc>> = shared.iter().map(|abc| Rc::new(abc.clone())).collect();
    let indexing = AbcIndexing::with_abcs(None, &rcs);
    snaps
        .iter()
        .enumerate()
        .map(|(index, snap)| {
            render_one_with(snap, shared, &indexing, index, swf_version, settings, None)
        })
        .collect()
}

/// Sequential reference for the settings-carrying
/// entry: shared index built once, packs in order,
/// on a pool-of-1 worker (never inline on the
/// caller thread) so seq/par are
/// environment-identical by construction (user
/// direction 2026-12-18; inline-sequential
/// asymmetry caused intermittent seq≠par
/// divergence, FLEX-250 gate).
#[must_use]
pub fn to_source_packs_sequential_with_settings(
    packs: &[ScriptPack],
    swf_version: i32,
    settings: &BatchPackSettings,
) -> Vec<BatchPackOutcome> {
    let (snaps, shared) = snapshot_settings(packs);
    let pool = build_decompile_pool(1);
    pool.install(|| render_sequential_settings(&snaps, &shared, settings, swf_version))
}

/// Sequential reference for the indexed entry:
/// SWF-wide shared index built once, packs in
/// order, on a pool-of-1 worker (never inline on
/// the caller thread) so seq/par are
/// environment-identical by construction (user
/// direction 2026-12-18; inline-sequential
/// asymmetry caused intermittent seq≠par
/// divergence, FLEX-250 gate). Outcomes
/// identical to the parallel indexed entry.
#[must_use]
pub fn to_source_packs_sequential_indexed(
    packs: &[ScriptPack],
    swf_version: i32,
    settings: &BatchPackSettings,
    index_abcs: &[Rc<Abc>],
) -> Vec<BatchPackOutcome> {
    let (snaps, shared) = snapshot_settings_indexed(packs, index_abcs);
    let pool = build_decompile_pool(1);
    pool.install(|| render_sequential_settings(&snaps, &shared, settings, swf_version))
}
