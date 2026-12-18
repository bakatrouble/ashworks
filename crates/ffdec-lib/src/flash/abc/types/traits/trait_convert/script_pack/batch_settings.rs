// SPDX-License-Identifier: LGPL-3.0-or-later
//! Settings-carrying parallel batch pack rendering
//! (split from `batch` for the file-size cap;
//! FLEX-157 lane=xfl perf insert): exporter-shaped
//! rendering (settings-seeded `ConvertData`,
//! shared-snapshot indexing, exporter tails) with
//! index-ordered outcomes identical to the
//! sequential reference below.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use abc::structured::Abc;
use rayon::prelude::*;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;

use super::ScriptPack;
use crate::flash::abc::types::method_body::batch::build_decompile_pool;
use crate::flash::abc::types::method_body::panic_message;

use super::batch::{BatchPackError, BatchPackOutcome};

/// Exporter settings carried into batch renders
/// (mirrors the `ConvertData` seeding in the AS3
/// exporter's `render_pack`, plus the
/// include-all-classes document tail inputs).
/// The defaults-only entry points above leave
/// these at `ConvertData::new()` defaults.
#[derive(Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the Java ScriptExportSettings seed fields 1:1"
)]
pub struct BatchPackSettings {
    /// Java `ignoreFrameScripts`.
    pub ignore_frame_scripts: bool,
    /// Java `ignoreAccessibility`.
    pub ignore_accessibility: bool,
    /// Java `exportEmbed`.
    pub export_embed: bool,
    /// Java `exportEmbedFlaMode`.
    pub export_embed_fla_mode: bool,
    /// Java `assetsDir` (`None` keeps the default).
    pub assets_dir: Option<String>,
    /// Java `includeAllClasses` tail gate.
    pub include_all_classes: bool,
    /// Document class qualified name (tail owner).
    pub document_class: Option<String>,
    /// Synthesized [Embed] header lines by class
    /// (master `embed_lines_by_class` precompute;
    /// seeded into `ConvertData.embed_lines`).
    pub embed_lines: HashMap<String, Vec<String>>,
    /// Heuristic local variable naming
    /// (FLEX-251 port extension; default false).
    pub heuristic_local_names: bool,
    /// Deobfuscation level (FLEX-256; `None`
    /// = Java `autoDeobfuscate=false`).
    /// Seeds `ConvertData.deobfuscation_mode`
    /// (`DeobfuscationLevel.level()`).
    pub deobfuscation_level: Option<crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel>,
}

/// Settings-carrying pack snapshot: the pack's own
/// ABC is referenced by position into the shared
/// snapshot set (deduped by `Rc` identity), so the
/// worker index is built once per SWF snapshot set
/// instead of narrowing to the pack's single ABC.
pub(super) struct SettingsSnapshot {
    package_name: String,
    script_name: String,
    namespace_suffix: String,
    abc_index: usize,
    script_index: i32,
    trait_indices: Vec<usize>,
    is_simple: bool,
}

pub(super) fn snapshot_settings(packs: &[ScriptPack]) -> (Vec<SettingsSnapshot>, Vec<Abc>) {
    let mut shared: Vec<Abc> = Vec::new();
    let mut seen: Vec<usize> = Vec::new();
    let mut snaps = Vec::with_capacity(packs.len());
    for pack in packs {
        let ptr = Rc::as_ptr(&pack.abc) as usize;
        let abc_index = if let Some(pos) = seen.iter().position(|&p| p == ptr) {
            pos
        } else {
            seen.push(ptr);
            shared.push(pack.abc.as_ref().clone());
            shared.len() - 1
        };
        snaps.push(SettingsSnapshot {
            package_name: pack.package_name.clone(),
            script_name: pack.script_name.clone(),
            namespace_suffix: pack.namespace_suffix.clone(),
            abc_index,
            script_index: pack.script_index,
            trait_indices: pack.trait_indices.clone(),
            is_simple: pack.is_simple,
        });
    }
    (snaps, shared)
}

static BATCH_CALL_SEQ: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    /// Per-thread shared-index cache keyed by batch
    /// call id: built once per worker thread per call
    /// from the same snapshot set, so every worker's
    /// index content is identical (position-keyed
    /// lookups; `AbcIndexing` itself is `Rc`-bound and
    /// cannot cross threads).
    static INDEX_CACHE: RefCell<Option<(usize, Rc<AbcIndexing>)>> =
        const { RefCell::new(None) };
}

pub(crate) fn cached_indexing(batch_id: usize, shared: &[Abc]) -> Rc<AbcIndexing> {
    INDEX_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((id, indexing)) = slot.as_ref()
            && *id == batch_id
        {
            return indexing.clone();
        }
        let rcs: Vec<Rc<Abc>> = shared.iter().map(|abc| Rc::new(abc.clone())).collect();
        let indexing = Rc::new(AbcIndexing::with_abcs(None, &rcs));
        *slot = Some((batch_id, indexing.clone()));
        indexing
    })
}

/// Renders one pack with exporter settings + tails
/// (Java `ScriptPack.export` shape): settings-seeded
/// `ConvertData`, shared-index `convert_pack` +
/// `to_source_pack`, then the include-all-classes
/// and generated-namespaces tails.
#[allow(
    clippy::too_many_arguments,
    reason = "batch render carries snapshot, shared ABCs, indexing, settings and optional render seed"
)]
pub(super) fn render_one_with(
    snap: &SettingsSnapshot,
    shared: &[Abc],
    indexing: &AbcIndexing,
    pack_index: usize,
    swf_version: i32,
    settings: &BatchPackSettings,
    render_seed: Option<std::sync::Arc<crate::flash::abc::types::method_cache::MethodRenderSeed>>,
) -> BatchPackOutcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let abc_rc = Rc::new(shared[snap.abc_index].clone());
        let pack = ScriptPack {
            package_name: snap.package_name.clone(),
            script_name: snap.script_name.clone(),
            namespace_suffix: snap.namespace_suffix.clone(),
            abc: abc_rc,
            script_index: snap.script_index,
            trait_indices: snap.trait_indices.clone(),
            is_simple: snap.is_simple,
        };
        let mut convert_data = ConvertData::new();
        convert_data.parallel_seed = render_seed;
        convert_data.abc_pos = snap.abc_index;
        convert_data.ignore_frame_scripts = settings.ignore_frame_scripts;
        convert_data.ignore_accessibility = settings.ignore_accessibility;
        convert_data.export_embed = settings.export_embed;
        convert_data.export_embed_fla_mode = settings.export_embed_fla_mode;
        convert_data.embed_lines.clone_from(&settings.embed_lines);
        convert_data.heuristic_local_names = settings.heuristic_local_names;
        convert_data.deobfuscation_mode = settings
            .deobfuscation_level
            .map_or(0, |level| level.level());
        if let Some(assets_dir) = &settings.assets_dir {
            convert_data.assets_dir.clone_from(assets_dir);
        }
        let used: HashSet<String> = HashSet::new();
        let empty = pack.convert_pack(indexing, &mut convert_data, swf_version, &used);
        let mut generated =
            crate::flash::abc::types::traits::trait_convert::GeneratedNamespaces::new();
        let tokens = pack.to_source_pack_tokens(
            indexing,
            &mut convert_data,
            swf_version,
            empty,
            &used,
            &mut generated,
        );
        let mut text = crate::ir::tokens::tokens_to_string(&tokens);
        // Include-all-classes tail (ScriptPack.java:486-493).
        if settings.include_all_classes
            && settings.document_class.as_deref() == Some(pack.class_path_raw().as_str())
        {
            text.push_str("//Include all classes in the build\r\n");
            text.push_str("function __ffdec_include_classes():void { FFDecIncludeClasses; }");
        }
        // Generated-namespaces tail (ScriptPack.java:494-501).
        let generated: Vec<(String, String)> = generated
            .iter()
            .map(|(uri, chain)| (uri.clone(), chain.get_last().to_string()))
            .collect();
        for (uri, last) in generated {
            let escaped =
                crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(&uri);
            let _ = writeln!(text, "namespace {last} = \"{escaped}\";");
        }
        // Replacements tail is a no-op in the exporter
        // port (empty used set at shipped defaults).
        text
    }));
    match result {
        Ok(text) => BatchPackOutcome {
            pack_index,
            text,
            failure: None,
        },
        Err(payload) => BatchPackOutcome {
            pack_index,
            text: String::new(),
            failure: Some(BatchPackError::Panicked {
                pack_index,
                message: panic_message(&payload),
            }),
        },
    }
}

/// Parallel settings-carrying batch: index-ordered
/// outcomes identical to the sequential reference.
/// Always pool-executed (`threads` workers,
/// 0 = pool default, 1 = pool of one; user
/// direction 2026-12-18) — no sequential fallback.
#[must_use]
pub fn to_source_packs_parallel_with_settings(
    packs: &[ScriptPack],
    swf_version: i32,
    threads: usize,
    settings: &BatchPackSettings,
) -> Vec<BatchPackOutcome> {
    let pool = build_decompile_pool(threads);
    let (snaps, shared_vec) = snapshot_settings(packs);
    let shared = std::sync::Arc::new(shared_vec);
    let batch_id = BATCH_CALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let seed = std::sync::Arc::new(crate::flash::abc::types::method_cache::MethodRenderSeed {
        batch_id,
        abcs: std::sync::Arc::clone(&shared),
    });
    pool.install(|| {
        snaps
            .par_iter()
            .enumerate()
            .map(|(index, snap)| {
                let indexing = cached_indexing(batch_id, &shared);
                render_one_with(
                    snap,
                    &shared,
                    &indexing,
                    index,
                    swf_version,
                    settings,
                    Some(std::sync::Arc::clone(&seed)),
                )
            })
            .collect::<Vec<BatchPackOutcome>>()
    })
}

/// Indexed snapshot: shared set starts from the
/// caller's SWF-wide ABC list (positions match
/// `Swf::abc_index()` construction), pack ABCs
/// resolve by `Rc` pointer first, then by
/// content equality (distinct `abc_list()`
/// calls mint distinct `Rc`s), else append.
pub(super) fn snapshot_settings_indexed(
    packs: &[ScriptPack],
    index_abcs: &[Rc<Abc>],
) -> (Vec<SettingsSnapshot>, Vec<Abc>) {
    let mut shared: Vec<Abc> = index_abcs.iter().map(|abc| abc.as_ref().clone()).collect();
    let mut seen: Vec<(usize, usize)> = Vec::new();
    let mut snaps = Vec::with_capacity(packs.len());
    for pack in packs {
        let ptr = Rc::as_ptr(&pack.abc) as usize;
        let abc_index = if let Some(pos) = index_abcs
            .iter()
            .position(|abc| Rc::as_ptr(abc) as usize == ptr)
        {
            pos
        } else if let Some(&(_, pos)) = seen.iter().find(|&&(p, _)| p == ptr) {
            pos
        } else if let Some(pos) = shared.iter().position(|abc| abc == pack.abc.as_ref()) {
            seen.push((ptr, pos));
            pos
        } else {
            seen.push((ptr, shared.len()));
            shared.push(pack.abc.as_ref().clone());
            shared.len() - 1
        };
        snaps.push(SettingsSnapshot {
            package_name: pack.package_name.clone(),
            script_name: pack.script_name.clone(),
            namespace_suffix: pack.namespace_suffix.clone(),
            abc_index,
            script_index: pack.script_index,
            trait_indices: pack.trait_indices.clone(),
            is_simple: pack.is_simple,
        });
    }
    (snaps, shared)
}

/// Parallel indexed batch (exporter shape):
/// renders against the SWF-wide index set
/// (`index_abcs`, position-aligned with
/// `Swf::abc_index()`) instead of narrowing to
/// the packs' own ABCs — cross-ABC lookups
/// resolve exactly as the sequential exporter
/// renders. Index-ordered outcomes identical
/// to the sequential indexed reference. Always
/// pool-executed (`threads` workers, 0 = pool
/// default, 1 = pool of one; user direction
/// 2026-12-18) — no sequential fallback.
#[must_use]
pub fn to_source_packs_parallel_indexed(
    packs: &[ScriptPack],
    swf_version: i32,
    threads: usize,
    settings: &BatchPackSettings,
    index_abcs: &[Rc<Abc>],
) -> Vec<BatchPackOutcome> {
    let pool = build_decompile_pool(threads);
    let (snaps, shared_vec) = snapshot_settings_indexed(packs, index_abcs);
    let shared = std::sync::Arc::new(shared_vec);
    let batch_id = BATCH_CALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let seed = std::sync::Arc::new(crate::flash::abc::types::method_cache::MethodRenderSeed {
        batch_id,
        abcs: std::sync::Arc::clone(&shared),
    });
    pool.install(|| {
        snaps
            .par_iter()
            .enumerate()
            .map(|(index, snap)| {
                let indexing = cached_indexing(batch_id, &shared);
                render_one_with(
                    snap,
                    &shared,
                    &indexing,
                    index,
                    swf_version,
                    settings,
                    Some(std::sync::Arc::clone(&seed)),
                )
            })
            .collect::<Vec<BatchPackOutcome>>()
    })
}
