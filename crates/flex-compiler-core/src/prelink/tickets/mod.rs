//! Exact file-private namespace tickets: the offline-validated
//! batch2 counter simulation, run by [`DependencyPreLink`] at each
//! unit's `generate` over the current driver snapshot. Segments
//! mirror Java (`CompilerAPI.batch`/`batch2` + `reuse`):
//!
//! * B1 runs two `batch2` iterations when a document host carries
//!   bindings — the first host `generate` fails on the watcher
//!   circularity (no bytecode, so not compiled), `unitsReset`+
//!   `reuse` reset every not-yet-generated unit, and the second
//!   iteration assigns final tickets: deferred units (typeInfo
//!   cleared) mint ahead of the watcher companion appended at the
//!   host's second generate.
//! * The PreLink segment appends `_Styles` units first.
//! * The postRun segment appends FlexInit, then the loader
//!   subclass (SystemManager/FlexModuleFactory), each its own
//!   counter-reset segment.
//!
//! Graph construction lives in `graph`, stage execution in
//! `sim`, readiness in `check`.

mod check;
mod deferred;
#[doc(hidden)]
pub mod graph;
#[doc(hidden)]
pub mod sim;

use std::cell::RefCell;
use std::collections::HashSet;

use super::DependencyPreLink;
use crate::cache_hash::Hash64;
use crate::{CompilationUnit, GeneratedKind};
use graph::{Catalog, build_graph};

thread_local! {
    static CATALOG_CACHE: RefCell<Option<(String, Catalog)>> = const { RefCell::new(None) };
}

fn with_catalog<R>(swc: &crate::resolve::SwcLibpath, run: impl FnOnce(&Catalog) -> R) -> R {
    let key = swc.locations().join("\u{1f}");
    CATALOG_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        let stale = slot.as_ref().is_none_or(|(held, _)| *held != key);
        if stale {
            *slot = Some((key, Catalog::load(swc)));
        }
        match slot.as_ref() {
            Some((_, catalog)) => run(catalog),
            None => run(&Catalog {
                swc_scripts: Vec::new(),
                player_scripts: Vec::new(),
                player_defs: HashSet::new(),
                components: HashSet::new(),
            }),
        }
    })
}

/// Slice 14: cached result of one full ticket simulation over the
/// current graph input snapshot. `tickets[i]` is the simulation's
/// ticket for `units[i]` (None for FrameworkVersion/minting-less
/// nodes). Valid only while `fingerprint` matches the snapshot.
#[derive(Debug)]
pub(crate) struct TicketMemo {
    fingerprint: u64,
    tickets: Vec<Option<u32>>,
}

fn generated_kind_code(kind: GeneratedKind) -> u8 {
    match kind {
        GeneratedKind::None => 0,
        GeneratedKind::FlexInit => 1,
        GeneratedKind::Styles => 2,
        GeneratedKind::BundleInfo => 3,
        GeneratedKind::SystemManagerLoader => 4,
        GeneratedKind::ModuleFactoryLoader => 5,
        GeneratedKind::WatcherSetup => 6,
        GeneratedKind::EmbedAsset => 7,
        GeneratedKind::CssEmbedAsset => 8,
        GeneratedKind::FontEmbedAsset => 9,
        GeneratedKind::OtherGenerated => 10,
        GeneratedKind::FrameworkVersion => 11,
    }
}

/// Fingerprint of every `units` / graph input `build_graph` and
/// `compute_deferred` read: unit order, generation kind, source
/// name, ordered definitions, ordered dependency/kinds pairs,
/// generated text for `.mxml` hosts (the only consumers of
/// `explicit_imports`), the initial source list, factor, and the
/// SWC catalog key. Unrelated live fields (workflow bits, tickets,
/// generated text of non-MXML units, bytes/diagnostics) are
/// deliberately excluded so a replay restoring them keeps hitting.
fn snapshot_fingerprint(
    units: &[CompilationUnit],
    initial_sources: &[String],
    factor: u32,
    catalog_key: &str,
) -> u64 {
    let mut hash = Hash64::new("flex-ticket-snapshot-v1");
    hash.count(u64::try_from(units.len()).unwrap_or(u64::MAX));
    for unit in units {
        hash.feed(&[generated_kind_code(unit.generated_kind)]);
        hash.text(&unit.source_name);
        hash.count(u64::try_from(unit.definitions.len()).unwrap_or(u64::MAX));
        for definition in &unit.definitions {
            hash.text(definition);
        }
        hash.count(u64::try_from(unit.dependencies.len()).unwrap_or(u64::MAX));
        for (index, dependency) in unit.dependencies.iter().enumerate() {
            hash.text(dependency);
            hash.text(unit.dependency_kinds.get(index).map_or("", String::as_str));
        }
        let mxml = sim::has_ext(&unit.source_name, "mxml");
        hash.boolean(mxml);
        if mxml {
            hash.opt_text(unit.generated_text.as_ref());
        }
    }
    hash.count(u64::try_from(initial_sources.len()).unwrap_or(u64::MAX));
    for source in initial_sources {
        hash.text(source);
    }
    hash.count(u64::from(factor));
    hash.text(catalog_key);
    hash.finish()
}

impl DependencyPreLink {
    /// Assign `units[idx].file_private_ticket` from a fresh
    /// simulation over the current snapshot. Runs at the unit's
    /// `generate` (the port's emission point), so companion units
    /// see final host dependencies; the initial-batch host sees
    /// its parse1 snapshot and takes the simulation's root mint.
    ///
    /// Slice 14: the simulation is a pure function of the graph
    /// input snapshot, so one run yields the ticket for every unit;
    /// repeated calls on an unchanged snapshot (a warm cache replay
    /// only restores effects outside the graph inputs) reuse the
    /// cached ticket vector instead of rebuilding the graph per
    /// unit. Any graph-relevant mutation changes the fingerprint
    /// and recomputes the full simulation exactly as before.
    pub(super) fn assign_ticket_for(
        &mut self,
        units: &mut [CompilationUnit],
        idx: usize,
        factor: u32,
    ) {
        let Some(swc) = self.swc.as_ref() else {
            return;
        };
        if units
            .get(idx)
            .is_none_or(|unit| unit.generated_kind == GeneratedKind::FrameworkVersion)
        {
            return;
        }
        let catalog_key = swc.locations().join("\u{1f}");
        let fingerprint = snapshot_fingerprint(units, &self.initial_sources, factor, &catalog_key);
        if let Some(memo) = &self.ticket_memo
            && memo.fingerprint == fingerprint
        {
            if let Some(unit) = units.get_mut(idx) {
                unit.file_private_ticket = memo.tickets.get(idx).copied().flatten();
            }
            return;
        }
        let initial_sources = self.initial_sources.clone();
        let tickets = with_catalog(swc, |catalog| {
            let mut graph = build_graph(units, catalog, &initial_sources, factor);
            let sim = &mut graph.sim;
            for &root in &graph.roots {
                sim.append(root);
            }
            for &builtin in &graph.builtin_nodes {
                sim.append(builtin);
            }
            sim.phase = 1;
            sim.batch2();
            sim.phase = 2;
            // Iteration-1 abort at the host generate: the host's
            // `generate` fails on the watcher circularity (no
            // bytecode), so `unitsReset`+`reuse`
            // (CompilerAPI.java:1298,1758) reset every unit that has
            // not generated — the host included — and the second
            // iteration assigns final tickets as the deferred units
            // (typeInfo cleared) mint ahead of the watcher companion
            // appended at the host's second generate.
            sim.units_reset();
            sim.batch2();
            sim.counter = 0;
            // PreLink segment: Styles appended first (mints $0 in
            // Java), the dep closure completes here.
            for &extra in &graph.extra.clone() {
                sim.append(extra);
            }
            sim.batch2();
            sim.counter = 0;
            // postRun segment: FlexInit, then the loader subclass.
            for &unit in &graph.postrun.clone() {
                sim.append(unit);
            }
            sim.batch();
            sim.counter = 0;
            sim.batch2();
            graph
                .app_node_of_unit
                .iter()
                .map(|entry| (*entry).and_then(|node| graph.sim.nodes[node].ticket))
                .collect::<Vec<_>>()
        });
        let ticket = tickets.get(idx).copied().flatten();
        self.ticket_memo = Some(TicketMemo {
            fingerprint,
            tickets,
        });
        if let Some(unit) = units.get_mut(idx) {
            unit.file_private_ticket = ticket;
        }
    }
}
