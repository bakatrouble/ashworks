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

impl DependencyPreLink {
    /// Assign `units[idx].file_private_ticket` from a fresh
    /// simulation over the current snapshot. Runs at the unit's
    /// `generate` (the port's emission point), so companion units
    /// see final host dependencies; the initial-batch host sees
    /// its parse1 snapshot and takes the simulation's root mint.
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
        let initial_sources = self.initial_sources.clone();
        let ticket = with_catalog(swc, |catalog| {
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
                .get(idx)
                .copied()
                .flatten()
                .and_then(|node| graph.sim.nodes[node].ticket)
        });
        if let Some(unit) = units.get_mut(idx) {
            unit.file_private_ticket = ticket;
        }
    }
}
