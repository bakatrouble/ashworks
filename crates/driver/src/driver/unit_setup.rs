//! Unit-list setup for the driver: fresh-unit creation, source→unit
//! pairing, and generate-time unit context fills.

/// Cumulative diagnostic count (`ThreadLocalToolkit.errorCount()`):
/// a pre-rendered block entry carries its own `Error:` count, every
/// other failure counts once.
pub(super) fn error_count(errors: &[CompileError]) -> usize {
    errors
        .iter()
        .map(|error| match error {
            CompileError::ReportedDiagnostics { errors, .. } => *errors,
            CompileError::TooManyErrors { count, .. }
            | CompileError::MultipleFailures { count, .. } => *count,
            _ => 1,
        })
        .sum()
}

/// Cap-exceeded bail carrying every recorded failure, so callers
/// surface each error individually (the reference logs every
/// diagnostic as it is emitted before the cap stops the compile).
pub(super) fn too_many_errors(errors: &[CompileError]) -> CompileError {
    CompileError::TooManyErrors {
        count: error_count(errors),
        errors: errors.to_vec(),
    }
}

/// Batch-settle failure: the single recorded failure verbatim, or
/// every failure recorded since the batch started when there are
/// several (never just the first).
pub(super) fn settle_failure(errors_since: &[CompileError]) -> CompileError {
    if errors_since.len() == 1 {
        errors_since[0].clone()
    } else {
        CompileError::MultipleFailures {
            count: error_count(errors_since),
            errors: errors_since.to_vec(),
        }
    }
}

use std::collections::HashSet;

use crate::{CompilationUnit, CompileError, Driver, GeneratedKind, Source, Stage, SubCompiler};

/// Create a `CompilationUnit` for every source lacking one. A
/// source no compiler supports records the error and bails, like
/// Java's error-count path (`CompilerAPI.getCompiler` miss).
pub(super) fn ensure_fresh_units(
    sources: &[Source],
    units: &mut Vec<CompilationUnit>,
    compilers: &[&dyn SubCompiler],
    errors: &mut Vec<CompileError>,
) -> Result<(), CompileError> {
    let known: HashSet<String> = units.iter().map(|u| u.source_name.clone()).collect();
    for s in sources {
        if !known.contains(&s.name) {
            if compilers
                .iter()
                .copied()
                .find(|c| c.is_supported(&s.mime))
                .is_none()
            {
                let error = CompileError::NoCompilerForMime {
                    source: s.name.clone(),
                    mime: s.mime.clone(),
                };
                errors.push(error.clone());
                return Err(error);
            }
            let mut unit = CompilationUnit::for_source(s);
            unit.stamp_unit_id(ash_ids::UnitId::new(
                u32::try_from(units.len()).unwrap_or(u32::MAX),
            ));
            units.push(unit);
        }
    }
    Ok(())
}

/// Index of the unit for `name`. [`ensure_fresh_units`] creates a
/// unit for every source before `batch` runs, so this lookup
/// cannot fail in practice.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "ensure_fresh_units creates a unit for every source before batch runs"
)]
pub(super) fn unit_idx(units: &[CompilationUnit], name: &str) -> usize {
    units
        .iter()
        .position(|u| u.source_name == name)
        .expect("unit ensured")
}

/// Source-name → unit-index map for one sweep: replaces
/// per-source linear [`unit_idx`] scans, which made every stage
/// sweep O(n²) string compares. First unit wins on duplicate
/// names, matching `position` semantics exactly.
pub(super) fn unit_positions(units: &[CompilationUnit]) -> std::collections::HashMap<&str, usize> {
    let mut map = std::collections::HashMap::with_capacity(units.len());
    for (i, u) in units.iter().enumerate() {
        map.entry(u.source_name.as_str()).or_insert(i);
    }
    map
}

/// `(source_index, unit_index)` pairs still pending `stage`, in
/// source order (the pending-list prologue every batch1 sweep
/// shared verbatim; dedup onto [`unit_positions`]).
pub(super) fn pending_units(
    sources: &[Source],
    units: &[CompilationUnit],
    stage: Stage,
) -> Vec<(usize, usize)> {
    let positions = unit_positions(units);
    sources
        .iter()
        .enumerate()
        .filter_map(|(si, s)| {
            let idx = unit_index(&positions, &s.name);
            (!units[idx].workflow.has(stage)).then_some((si, idx))
        })
        .collect()
}

/// Lookup in a [`unit_positions`] map (same impossibility contract
/// as [`unit_idx`]: `ensure_fresh_units` ran before the sweep).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "ensure_fresh_units creates a unit for every source before batch runs"
)]
pub(super) fn unit_index(map: &std::collections::HashMap<&str, usize>, name: &str) -> usize {
    *map.get(name).expect("unit ensured")
}

/// Forward-reference placeholders for one unit (see
/// [`CompilationUnit::placeholders`]): classes named by another
/// unit's references keep placeholder slots. Recomputed at
/// `generate` time from the parse-1/generate-time censuses.
pub(super) fn fill_placeholders(units: &mut [CompilationUnit], idx: usize) {
    if idx == 0 {
        return;
    }
    let holders = crate::placeholders::placeholder_holders(units, idx);
    units[idx].deps.placeholders = holders;
}

/// Cross-unit class table for the serial `generate` path (slice
/// 15): mirrors the parallel replay's shared `Arc` (slice 13)
/// while keeping exact input equality. The table is reused across
/// consecutive serial `generate` entries only while the cached
/// table's input censuses still match; it rebuilds when the last
/// generated unit's census changed (restore/record/generate), when
/// the unit list length moved, or after any non-generate stage /
/// parallel hook (explicit `invalidate`). This also lets the
/// generate key's sorted-external memo hit the same `Arc` for
/// every unit instead of rebuilding a fresh table + sort per unit.
#[derive(Debug, Default)]
pub(super) struct ExternalClassCache {
    table: Option<(
        usize,
        std::sync::Arc<ash_abc_emit::emitter::ExternalClasses>,
    )>,
    /// `(unit_idx, census at the unit's generate entry)` for the
    /// last serial `generate` fill; validated before the next reuse.
    last: Option<(usize, Vec<ash_abc_emit::emitter::ClassCensus>)>,
}

impl ExternalClassCache {
    /// Drop the cached table and provenance (stage/batch/hook
    /// boundaries where units or censuses may change).
    pub(super) fn invalidate(&mut self) {
        self.table = None;
        self.last = None;
    }

    /// Assign `units[idx].external_classes` the exact merged table
    /// of every unit's current census, reusing the previous shared
    /// `Arc` when no input changed.
    pub(super) fn fill(&mut self, units: &mut [CompilationUnit], idx: usize) {
        if self
            .table
            .as_ref()
            .is_some_and(|(len, _)| *len != units.len())
        {
            self.invalidate();
        }
        if let Some((last_idx, last_census)) = &self.last
            && units
                .get(*last_idx)
                .is_none_or(|unit| unit.class_census != *last_census)
        {
            self.invalidate();
        }
        if self.table.is_none() {
            let table = std::sync::Arc::new(merged_external_classes(units));
            self.table = Some((units.len(), table));
        }
        self.last = Some((idx, units[idx].class_census.clone()));
        if let Some((_, table)) = &self.table {
            units[idx].external_classes = std::sync::Arc::clone(table);
        }
    }
}

/// The merged cross-unit class table (slice 13: the generate
/// replay caches one computation per sweep and clones it
/// per unit, invalidating only when a record application
/// or cache restore actually changes a unit's census).
pub(super) fn merged_external_classes(
    units: &[CompilationUnit],
) -> ash_abc_emit::emitter::ExternalClasses {
    let rows: Vec<_> = units
        .iter()
        .flat_map(|u| u.class_census.iter().cloned())
        .collect();
    let mut out = ash_abc_emit::emitter::ExternalClasses::from_censuses(rows);
    // Referenced-name census (recorded with the class census, so the
    // cache key above covers its changes): dotted names any unit
    // references or carries as a resolved dependency, for bare-name
    // resolution through wildcard imports when no library chain
    // source covers the name.
    out.referenced = units
        .iter()
        .flat_map(|u| {
            u.deps
                .referenced
                .iter()
                .map(|q| q.dotted().to_string())
                .chain(u.deps.list.iter().map(|d| d.name.dotted().to_string()))
        })
        .collect();
    out
}

impl Driver<'_> {
    /// Assign `units[idx].file_private_rank`: the unit's index in
    /// the sorted distinct source names of the current unit list
    /// (framework stamp excluded — it never emits through the
    /// emitter). This replaces the former Java ticket simulation:
    /// any unique deterministic naming is semantically equivalent
    /// because the merge occurrence-keys private namespaces (and
    /// zeroes their names with debugging off), so only the name
    /// string in unoptimized/debug ABC observes the value. See
    /// The sorted-name
    /// snapshot is cached and rebuilt only when the name set
    /// changes; assignment itself is a map lookup, safe to run in
    /// the serial generate replay before the cache gate (the rank
    /// feeds the unit-state cache fingerprint).
    pub(super) fn assign_file_private_rank(&mut self, units: &mut [CompilationUnit], idx: usize) {
        let Some(unit) = units.get(idx) else {
            return;
        };
        if unit.generated.kind() == GeneratedKind::FrameworkVersion {
            return;
        }
        let mut names: Vec<String> = units
            .iter()
            .filter(|u| u.generated.kind() != GeneratedKind::FrameworkVersion)
            .map(|u| u.source_name.clone())
            .collect();
        names.sort_unstable();
        names.dedup();
        let stale = self
            .file_private_rank_map
            .as_ref()
            .is_none_or(|(held, _)| *held != names);
        if stale {
            let map: std::collections::HashMap<String, u32> = names
                .iter()
                .enumerate()
                .map(|(pos, name)| (name.clone(), u32::try_from(pos).unwrap_or(u32::MAX)))
                .collect();
            self.file_private_rank_map = Some((names, map));
        }
        let rank = self
            .file_private_rank_map
            .as_ref()
            .and_then(|(_, map)| map.get(&units[idx].source_name).copied());
        units[idx].file_private_rank = rank;
    }
}
