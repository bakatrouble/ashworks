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
            CompileError::TooManyErrors { count } => *count,
            _ => 1,
        })
        .sum()
}

use std::collections::HashSet;

use crate::{CompilationUnit, CompileError, Source, SubCompiler};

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
            units.push(CompilationUnit::for_source(s));
        }
    }
    Ok(())
}

/// Index of the unit for `name`. [`ensure_fresh_units`] creates a
/// unit for every source before `batch` runs, so this lookup
/// cannot fail in practice.
#[must_use]
#[allow(
    clippy::expect_used,
    reason = "ensure_fresh_units creates a unit for every source before batch runs"
)]
pub(super) fn unit_idx(units: &[CompilationUnit], name: &str) -> usize {
    units
        .iter()
        .position(|u| u.source_name == name)
        .expect("unit ensured")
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
    units[idx].placeholders = holders;
}

/// Cross-unit class table for one unit (every unit's census merged).
pub(super) fn fill_external_classes(units: &mut [CompilationUnit], idx: usize) {
    units[idx].external_classes = std::sync::Arc::new(merged_external_classes(units));
}

/// The merged cross-unit class table (slice 13: the generate
/// replay caches one computation per sweep and clones it
/// per unit, invalidating only when a record application
/// or cache restore actually changes a unit's census).
pub(super) fn merged_external_classes(units: &[CompilationUnit]) -> abc::emitter::ExternalClasses {
    let rows: Vec<_> = units
        .iter()
        .flat_map(|u| u.class_census.iter().cloned())
        .collect();
    abc::emitter::ExternalClasses::from_censuses(rows)
}
