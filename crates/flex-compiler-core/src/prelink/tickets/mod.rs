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

mod catalog;
mod check;
mod deferred;
#[doc(hidden)]
pub mod graph;
#[doc(hidden)]
pub mod sim;
mod wiring;

use std::cell::RefCell;
use std::collections::HashSet;

use super::DependencyPreLink;
use crate::{CompilationUnit, GeneratedKind};
use graph::{Catalog, build_graph};
use sim::has_ext;

// Per-thread single-entry cache, keyed by the joined SWC
// locations. Deliberate (FLEX-1 audit): ticket assignment runs
// only on the calling thread in the generate replay (slices
// 5-6), so no unit's ticket work ever crosses threads, and
// `Catalog::load` is a pure function of the locations key —
// each thread's copy is immutable and identical. A process-wide
// single-entry cache would add lock traffic and cross-compile
// thrash between differing location keys for no sharing win
// on the current schedule; if ticket assignment ever moves
// onto workers, convert this to a shared `Arc<Catalog>` slot
// keyed the same way (load outside the lock, clone the `Arc`).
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
            None => run(&Catalog::from_scripts(
                Vec::new(),
                Vec::new(),
                HashSet::new(),
                HashSet::new(),
            )),
        }
    })
}

/// Snapshot of one unit's graph-relevant fields (everything
/// `build_graph` / `compute_deferred` read; `generated_text`
/// only participates for `.mxml` hosts, the one reader of it in
/// the ticket graph). Exact equality — no hashing.
#[derive(Debug)]
struct UnitGraphInputs {
    source_name: String,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    dependency_kinds: Vec<String>,
    generated_kind: GeneratedKind,
    host_generated_text: Option<String>,
    /// `Source.size()` charged by `calculateBudget`; a size change
    /// re-cuts budgeted waves, so it participates in cache identity.
    size: u32,
}

impl UnitGraphInputs {
    fn capture(unit: &CompilationUnit, size: u32) -> Self {
        let is_host = has_ext(&unit.source_name, "mxml");
        Self {
            source_name: unit.source_name.clone(),
            definitions: unit.definitions.clone(),
            dependencies: unit.dependencies.clone(),
            dependency_kinds: unit.dependency_kinds.clone(),
            generated_kind: unit.generated_kind,
            host_generated_text: is_host.then(|| unit.generated_text.clone()).flatten(),
            size,
        }
    }

    fn matches(&self, unit: &CompilationUnit, size: u32) -> bool {
        self.size == size
            && self.source_name == unit.source_name
            && self.generated_kind == unit.generated_kind
            && self.definitions == unit.definitions
            && self.dependencies == unit.dependencies
            && self.dependency_kinds == unit.dependency_kinds
            && if has_ext(&unit.source_name, "mxml") {
                self.host_generated_text == unit.generated_text
            } else {
                self.host_generated_text.is_none()
            }
    }
}

/// Slice 31: memo of the last full ticket simulation (the
/// `assign_file_private_tickets` rebuild + run is ~4ms, and
/// the graph inputs are unchanged across many consecutive
/// units in a generate sweep — plain records mutate no
/// graph-read field, and a fresh embedded batch repeats one
/// snapshot). Exact input equality decides reuse; the
/// simulation is a deterministic function of these inputs,
/// so every node ticket is identical.
#[derive(Debug)]
pub(super) struct TicketCache {
    swc_locations: Vec<String>,
    factor: u32,
    /// Driver symbol-table version the cached known-defs were
    /// reported at (probed additions are deterministic given the
    /// unit snapshot, which `matches` also compares).
    known_version: u64,
    initial_sources: Vec<String>,
    units: Vec<UnitGraphInputs>,
    tickets: Vec<Option<u32>>,
}

impl TicketCache {
    fn matches(
        &self,
        swc_locations: &[String],
        factor: u32,
        known_version: u64,
        initial_sources: &[String],
        units: &[CompilationUnit],
        sizes: &[u32],
    ) -> bool {
        self.swc_locations == swc_locations
            && self.factor == factor
            && self.known_version == known_version
            && self.initial_sources == initial_sources
            && self.units.len() == units.len()
            && self
                .units
                .iter()
                .zip(units.iter().zip(sizes))
                .all(|(snap, (unit, &size))| snap.matches(unit, size))
    }
}

impl DependencyPreLink {
    /// Driver-universe definitions with no graph node: reported
    /// symbol-table names plus dependency names of snapshot units
    /// the source path can pull (`findDefinition`'s source-path
    /// arm, `CompilerAPI.java:3899-3914`). `SourcePath` caches
    /// hits/misses, so repeat probes are map lookups.
    fn external_known_defs(&self, units: &[CompilationUnit]) -> HashSet<String> {
        let mut known = self.known_defs.clone();
        for unit in units {
            for dep in &unit.dependencies {
                let dotted = dep.replace(':', ".");
                if known.contains(&dotted) || known.contains(dep) {
                    continue;
                }
                if self.source_path.resolve_source(dep).is_some() {
                    known.insert(dotted);
                }
            }
        }
        known
    }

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
        let swc_locations = swc.locations().to_vec();
        // Real sizes when the driver reported them this batch;
        // otherwise the simulation stand-in (matches `build_graph`).
        let sizes: Vec<u32> = units
            .iter()
            .map(|unit| {
                self.source_sizes
                    .get(&unit.source_name)
                    .copied()
                    .unwrap_or(1000)
            })
            .collect();
        if let Some(cache) = self.ticket_cache.as_ref()
            && cache.matches(
                &swc_locations,
                factor,
                self.known_version,
                &self.initial_sources,
                units,
                &sizes,
            )
        {
            let ticket = cache.tickets.get(idx).copied().flatten();
            if let Some(unit) = units.get_mut(idx) {
                unit.file_private_ticket = ticket;
            }
            return;
        }
        let known_defs = self.external_known_defs(units);
        let known_version = self.known_version;
        let initial_sources = self.initial_sources.clone();
        let (ticket, tickets) = with_catalog(swc, |catalog| {
            let mut graph = build_graph(
                units,
                catalog,
                &initial_sources,
                factor,
                &sizes,
                &known_defs,
            );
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
            let tickets: Vec<Option<u32>> = graph
                .app_node_of_unit
                .iter()
                .map(|node| node.and_then(|n| graph.sim.nodes[n].ticket))
                .collect();
            let ticket = tickets.get(idx).copied().flatten();
            (ticket, tickets)
        });
        self.ticket_cache = Some(TicketCache {
            swc_locations,
            factor,
            known_version,
            initial_sources: self.initial_sources.clone(),
            units: units
                .iter()
                .zip(&sizes)
                .map(|(unit, &size)| UnitGraphInputs::capture(unit, size))
                .collect(),
            tickets,
        });
        if let Some(unit) = units.get_mut(idx) {
            unit.file_private_ticket = ticket;
        }
    }
}
