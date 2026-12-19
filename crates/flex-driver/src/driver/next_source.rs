//! `CompilerAPI.nextSource` target selection: 11 preference passes plus the
//! memory budget. Ported from `flex2/compiler/CompilerAPI.java`.
//!
//! Java citations (all in `apache-flex-sdk-4.16.1-src/modules/compiler/src/java/`):
//! - `flex2/compiler/CompilerAPI.java:784` — `maxBudget = 100, budget = 0`
//! - `flex2/compiler/CompilerAPI.java:801-817` — pass 1, generate
//! - `flex2/compiler/CompilerAPI.java:822-839` — pass 2, analyze3
//! - `flex2/compiler/CompilerAPI.java:841-859` — pass 3, analyze4
//! - `flex2/compiler/CompilerAPI.java:861-877` — pass 4, analyze1
//! - `flex2/compiler/CompilerAPI.java:878-889` — pass 5, preprocess (`w == 0`)
//! - `flex2/compiler/CompilerAPI.java:891-910` — pass 6, analyze2 for ABC
//! - `flex2/compiler/CompilerAPI.java:912-929` — pass 7, parse2 for ABC
//! - `flex2/compiler/CompilerAPI.java:931-947` — pass 8, parse1 for ABC
//! - `flex2/compiler/CompilerAPI.java:949-969` — pass 9, analyze2 for AS/MXML
//! - `flex2/compiler/CompilerAPI.java:971-989` — pass 10, parse2 for AS/MXML
//! - `flex2/compiler/CompilerAPI.java:991-1006` — pass 11, parse1 for AS/MXML
//! - `flex2/compiler/CompilerAPI.java:1050-1062` — `calculateBudget`
//! - `flex2/compiler/CompilerAPI.java:610` — `configuration...factor()`
//! - `flex2/compiler/common/CompilerConfiguration.java:1312` — `factor = 1000`
//! - `flex2/compiler/Source.java:380-383` — `size()` = backing file size
//! - `flex2/compiler/CompilerAPI.java:570-577` — postprocess after generate

use std::collections::HashMap;

use crate::{CompilationUnit, Source, Stage, mime};

/// `maxBudget` of `CompilerAPI.java:784`.
pub const MAX_BUDGET: f64 = 100.0;

/// `CompilerAPI.calculateBudget` (`:1050-1062`): MXML costs
/// `size * 4.5 / factor`, AS costs `size / factor`, everything else zero.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "Java calculateBudget divides a long file size in double arithmetic"
)]
pub fn calculate_budget(source: &Source, factor: u32) -> f64 {
    let size = source.size() as f64;
    match source.mime.as_str() {
        mime::MXML => size * 4.5 / f64::from(factor),
        mime::AS => size / f64::from(factor),
        _ => 0.0,
    }
}

/// Indices of sources selected for the next wave, in forward execution order.
///
/// Each pass scans sources in reverse (`CompilerAPI.java:802` etc.); a bit is
/// set when the unit's next pending stage matches that pass. Only the three
/// AS/MXML early-stage passes (9-11) consume budget. Postprocess is selected
/// independently (`CompilerAPI.java:570-577`), as it is in Java.
/// A unit at `stage` is a candidate exactly when its workflow has every
/// earlier stage set and not this one — Java's `(w & X) == 0` conjunction.
fn pending(unit: &CompilationUnit, stage: Stage) -> bool {
    !unit.workflow.is_done() && unit.workflow.next_pending() == Some(stage)
}

/// One reverse scan (`CompilerAPI.java:802` etc.) that never charges the
/// budget. The `budget < maxBudget` loop guard is preserved.
fn scan_free<F: FnMut(usize) -> bool>(bits: &mut [bool], budget: f64, mut matches: F) {
    for (i, bit) in bits.iter_mut().enumerate().rev() {
        if budget >= MAX_BUDGET {
            break;
        }
        if matches(i) {
            *bit = true;
        }
    }
}

/// One reverse scan charging the budget per selection (passes 9-11,
/// `CompilerAPI.java:965`, `:985`, `:1004`).
fn scan_budgeted<F: Fn(usize, Stage) -> bool>(
    bits: &mut [bool],
    budget: &mut f64,
    sources: &[Source],
    is_pending: &F,
    factor: u32,
    stage: Stage,
) {
    for (i, bit) in bits.iter_mut().enumerate().rev() {
        if *budget >= MAX_BUDGET {
            break;
        }
        if sources[i].mime != mime::ABC && is_pending(i, stage) {
            *budget += calculate_budget(&sources[i], factor);
            *bit = true;
        }
    }
}

#[must_use]
pub fn select_targets(sources: &[Source], units: &[CompilationUnit], factor: u32) -> Vec<usize> {
    // Java pairs a source with its unit by reference
    // (`CompilationUnit u = s.getCompilationUnit()`, `CompilerAPI.java:634`),
    // never by list position: PreLink may evict a unit whose source stays
    // (`units.retain` in `prelink`), so positional pairing would run stages
    // on the wrong units. Pair by source name (first unit wins, as in the
    // driver's name lookup); a source without a unit is never pending.
    let mut by_name: HashMap<&str, &CompilationUnit> = HashMap::new();
    for unit in units {
        by_name.entry(unit.source_name.as_str()).or_insert(unit);
    }
    let is_pending = |i: usize, stage: Stage| {
        by_name
            .get(sources[i].name.as_str())
            .is_some_and(|unit| pending(unit, stage))
    };

    let mut bits = vec![false; sources.len()];
    let mut budget = 0.0;

    // Passes 1-5 (`:801-889`): generate, analyze3, analyze4, analyze1,
    // preprocess (Java tests `w == 0` for preprocess).
    for stage in [
        Stage::Generate,
        Stage::Analyze3,
        Stage::Analyze4,
        Stage::Analyze1,
        Stage::Preprocess,
    ] {
        scan_free(&mut bits, budget, |i| is_pending(i, stage));
    }
    // Passes 6-8: ABC analyze2 / parse2 / parse1 (`:891-947`).
    for stage in [Stage::Analyze2, Stage::Parse2, Stage::Parse1] {
        scan_free(&mut bits, budget, |i| {
            sources[i].mime == mime::ABC && is_pending(i, stage)
        });
    }
    // Passes 9-11: AS/MXML analyze2 / parse2 / parse1 (`:949-1006`).
    for stage in [Stage::Analyze2, Stage::Parse2, Stage::Parse1] {
        scan_budgeted(&mut bits, &mut budget, sources, &is_pending, factor, stage);
    }
    // Postprocess: Java's batch2 runs it for every target whose generate
    // bit is set (`:570-577`), outside nextSource and outside the budget.
    for (i, bit) in bits.iter_mut().enumerate() {
        if is_pending(i, Stage::Postprocess) {
            *bit = true;
        }
    }

    bits.iter()
        .enumerate()
        .filter_map(|(i, set)| (*set).then_some(i))
        .collect()
}
