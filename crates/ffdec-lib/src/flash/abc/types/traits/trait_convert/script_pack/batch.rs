// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel batch script-pack conversion.
//!
//! Java shape this mirrors: FFDec's AS3 exporter
//! runs one `ExportPackTask` per pack on a fixed
//! pool when parallel export is enabled
//! (`AS3ScriptExporter.exportActionScript3`,
//! `AS3ScriptExporter.java:397`+, tasks submitted
//! after `:480`), and each pack export builds a
//! fresh `ConvertData`
//! (`ScriptPack.export`, `ScriptPack.java:588`).
//! Inside a pack, Java printing stays sequential:
//! the parallel trait path in `Traits.convert`
//! (`Traits.java:395-428`) covers only the
//! discard-output `NulWriter` pre-convert pass,
//! which this port does not have as a separate
//! phase (convert+print are fused lazily; see
//! `super` module doc). This batch therefore
//! parallelizes ACROSS packs only: within-pack
//! phases (`write_packaged_traits`, bare traits,
//! slotconsts, script initializer — `super::source`
//! / `super::phases`) run untouched, in order, on
//! one thread, with the pack's own fresh
//! `ConvertData` mutated exactly as sequentially.
//!
//! Documented deviations from a hypothetical
//! shared-caller sequential loop:
//! - `AbcIndexing` is rebuilt per pack from that
//!   pack's ABC (`with_abcs(None, [abc])`) instead
//!   of one SWF-wide index shared across packs:
//!   the index is `Rc`-bound and cannot cross
//!   threads. For the single-ABC case (the sample SWF)
//!   the rebuilt index is identical; cross-ABC
//!   dependency lookups in `writeImports` may see
//!   a narrower index (its method-info branch is
//!   already deferred, see `super` module doc).
//! - A caller that sequenced packs through one
//!   shared `ConvertData` would observe assigned
//!   values leaking across packs; Java's export
//!   shape (fresh per pack) is the contract here.
//!
//! Results are index-ordered and deterministic:
//! a panic in one pack becomes that pack's failure
//! entry (probe payload mapping), never a failed
//! batch. `ScriptPack` holds `Rc<Abc>`, so packs
//! are snapshotted into plain `Send` data on the
//! caller thread first; each worker rebuilds its
//! own `Rc<Abc>` + `ScriptPack` locally and only
//! rendered text crosses back.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ash_abc_core::structured::Abc;
use rayon::prelude::*;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::batch::build_decompile_pool;
use crate::flash::abc::types::method_body::panic_message;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;

use super::ScriptPack;
use super::ScriptPackSourceExt;
use crate::flash::abc::types::method_body::install_panic_message_hook;
use crate::flash::abc::types::traits::trait_convert::GeneratedNamespaces;

/// One pack failure (typed batch seam).
///
/// `Panicked` is the last-resort net for true invariants
/// and Java-port exception sites; its message comes from
/// the shared `panic_message`
/// mapping. Display matches the pre-240 string failure
/// byte for byte.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BatchPackError {
    /// The pack panicked; payload mapped via
    /// `panic_message`.
    #[error("pack {pack_index}: {message}")]
    Panicked {
        /// Position in the requested pack list.
        pack_index: usize,
        /// Mapped panic message.
        message: String,
    },
}

/// One pack outcome (success or typed failure).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPackOutcome {
    /// Position in the requested pack list.
    pub pack_index: usize,
    /// Rendered pack source (empty on failure).
    pub text: String,
    /// Typed failure (`None` on success).
    pub failure: Option<BatchPackError>,
}

impl BatchPackOutcome {
    /// Whether the pack converted cleanly.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.failure.is_none()
    }
}

/// Plain-`Send` pack snapshot (see module doc).
/// The ABC is shared by `Arc` across packs from
/// the same source ABC (deep-cloning
/// the whole ABC per pack dominated pack-heavy
/// exports; packs of one SWF share one ABC).
struct PackSnapshot {
    package_name: String,
    script_name: String,
    namespace_suffix: String,
    abc: std::sync::Arc<Abc>,
    script_index: i32,
    trait_indices: Vec<usize>,
    is_simple: bool,
}

fn snapshot(
    pack: &ScriptPack,
    abc_cache: &mut std::collections::HashMap<usize, std::sync::Arc<Abc>>,
) -> PackSnapshot {
    let key = Rc::as_ptr(&pack.abc) as usize;
    let abc = abc_cache
        .entry(key)
        .or_insert_with(|| std::sync::Arc::new(pack.abc.as_ref().clone()))
        .clone();
    PackSnapshot {
        package_name: pack.package_name.clone(),
        script_name: pack.script_name.clone(),
        namespace_suffix: pack.namespace_suffix.clone(),
        abc,
        script_index: pack.script_index,
        trait_indices: pack.trait_indices.clone(),
        is_simple: pack.is_simple,
    }
}

/// Snapshots all packs, deep-cloning each
/// distinct source ABC once.
fn snapshots(packs: &[ScriptPack]) -> Vec<PackSnapshot> {
    let mut abc_cache: std::collections::HashMap<usize, std::sync::Arc<Abc>> =
        std::collections::HashMap::new();
    packs
        .iter()
        .map(|pack| snapshot(pack, &mut abc_cache))
        .collect()
}

/// Worker ABC cache entry: `(Arc key, ABC, indexing)`.
type WorkerAbcEntry = (usize, Rc<Abc>, Rc<AbcIndexing>);

thread_local! {
    /// Per-thread `(Rc<Abc>, Rc<AbcIndexing>)` cache
    /// keyed by the snapshot `Arc<Abc>` allocation
    ///: pool threads render many packs
    /// of one ABC per batch, so the deep clone +
    /// indexing build happen once per thread per
    /// ABC instead of once per pack. The snapshot
    /// Arcs outlive the batch (and the pool
    /// threads die with it), so the key cannot be
    /// reused by a different ABC while cached.
    static WORKER_ABC_CACHE: std::cell::RefCell<Option<WorkerAbcEntry>> =
        const { std::cell::RefCell::new(None) };
}

/// Worker-local ABC + indexing for a snapshot,
/// cloned/built once per thread per ABC.
fn worker_abc(snap: &PackSnapshot) -> (Rc<Abc>, Rc<AbcIndexing>) {
    let key = std::sync::Arc::as_ptr(&snap.abc) as usize;
    WORKER_ABC_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((cached_key, abc_rc, indexing)) = slot.as_ref()
            && *cached_key == key
        {
            return (abc_rc.clone(), indexing.clone());
        }
        let abc_rc = Rc::new(snap.abc.as_ref().clone());
        let indexing = Rc::new(AbcIndexing::with_abcs(None, std::slice::from_ref(&abc_rc)));
        *slot = Some((key, abc_rc.clone(), indexing.clone()));
        (abc_rc, indexing)
    })
}

/// Renders one pack on the current thread:
/// fresh `ConvertData`, per-pack `AbcIndexing`,
/// `convert_pack` pre-convert then `to_source_pack`.
fn render_one(snap: &PackSnapshot, pack_index: usize, swf_version: i32) -> BatchPackOutcome {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let (abc_rc, indexing) = worker_abc(snap);
        let pack = ScriptPack {
            package_name: snap.package_name.clone(),
            script_name: snap.script_name.clone(),
            namespace_suffix: snap.namespace_suffix.clone(),
            abc: abc_rc.clone(),
            script_index: snap.script_index,
            trait_indices: snap.trait_indices.clone(),
            is_simple: snap.is_simple,
        };
        let mut convert_data = ConvertData::new();
        install_convert_hooks(&mut convert_data);
        let used: HashSet<String> = HashSet::new();
        let empty = pack.convert_pack(&indexing, &mut convert_data, swf_version, &used);
        let mut generated = GeneratedNamespaces::new();
        pack.to_source_pack_source(
            &indexing,
            &mut convert_data,
            swf_version,
            empty,
            &used,
            &mut generated,
        )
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

/// Sequential reference: packs in list order on
/// a pool-of-1 worker (never inline on the caller
/// thread) so seq/par are environment-identical
/// by construction — same
/// `DECOMPILE_WORKER_STACK_SIZE` stack and
/// fresh thread-local lifecycle (user direction
/// 2026-12-18; inline-sequential asymmetry
/// caused intermittent seq≠par divergence,
///  gate).
#[must_use]
pub fn to_source_packs_sequential(packs: &[ScriptPack], swf_version: i32) -> Vec<BatchPackOutcome> {
    install_panic_message_hook();
    let snaps: Vec<PackSnapshot> = snapshots(packs);
    let pool = build_decompile_pool(1);
    pool.install(|| {
        snaps
            .iter()
            .enumerate()
            .map(|(index, snap)| render_one(snap, index, swf_version))
            .collect::<Vec<BatchPackOutcome>>()
    })
}

/// Parallel batch: independent packs on a rayon
/// pool of `threads` workers (0 = pool default
/// sizing; 1 = pool of one worker), collected in
/// request order. Always pool-executed — no
/// sequential fallback for any size (user
/// direction 2026-12-18); outputs identical to
/// the sequential (pool-of-1) reference.
#[must_use]
pub fn to_source_packs_parallel(
    packs: &[ScriptPack],
    swf_version: i32,
    threads: usize,
) -> Vec<BatchPackOutcome> {
    install_panic_message_hook();
    let pool = build_decompile_pool(threads);
    let snaps: Vec<PackSnapshot> = snapshots(packs);
    pool.install(|| {
        snaps
            .par_iter()
            .enumerate()
            .map(|(index, snap)| render_one(snap, index, swf_version))
            .collect::<Vec<BatchPackOutcome>>()
    })
}
