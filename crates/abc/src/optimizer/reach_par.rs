//! Slice 20: parallel whole-file reachability (see
//! [`super::reach`]). The serial prelude in `reach.rs`
//! (alignment, hazard scan, bounds) is unchanged; everything
//! after it splits cleanly:
//!
//! - Per-candidate blocks, roots seeding and the body-table
//!   build are pure per-class/per-method maps over the shared
//!   read-only pool/model, collected in index order.
//! - The keep fixpoint's transfers are monotone (they only
//!   add class/method keeps; every condition reads static
//!   sites/names/excisable or the keep snapshot), so all fair
//!   iterations reach the same unique least fixpoint. The
//!   parallel form is a Jacobi delta iteration: shards read
//!   a snapshot and return newly-kept indices, the calling
//!   thread unions them in collection order, repeat until a
//!   round adds nothing — the identical final sets, hence
//!   the identical plan (removal lists are index-ordered,
//!   sites sorted in `finish_plan`).

use crate::structured::Abc;

use super::ir::IrMethod;
use super::reach::{DefinitionSite, ShakeDecision};
use super::reach_delta::{Deltas, class_deltas, method_deltas, script_deltas};
use super::reach_names::{ClassName, name_referenced_by_string, root_matches};
use super::reach_site::{definition_site, trivial_cinit};

/// Per-class candidate decision, mirroring the serial phase-1
/// order: unnameable → blocked, non-trivial cinit → blocked,
/// name-referenced-by-string → blocked, definition-site
/// error → blocked (with its reason), else the proven site.
fn per_class(
    abc: &Abc,
    irs: &[IrMethod],
    c: usize,
    name: Option<&ClassName>,
) -> (Option<&'static str>, Option<DefinitionSite>) {
    let Some(name) = name else {
        return (Some(super::reach::BLOCK_NAME), None);
    };
    if !trivial_cinit(abc, irs, c) {
        return (Some(super::reach::BLOCK_CINIT), None);
    }
    if name_referenced_by_string(&abc.pool, name) {
        return (Some(super::reach::BLOCK_NAME_STRING), None);
    }
    match definition_site(abc, irs, u32::try_from(c).unwrap_or(u32::MAX)) {
        Ok(site) => (None, Some(site)),
        Err(reason) => (Some(reason), None),
    }
}

/// Jacobi delta iterations to the least fixpoint: each round
/// shards scripts/classes/methods over the pool against the
/// keep snapshot, unions the deltas on this thread, and stops
/// when a round adds nothing.
#[allow(
    clippy::too_many_arguments,
    reason = "one fixpoint driver over shared statics + mutable keep sets"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one delta round: three shard collects + ordered union apply"
)]
fn fixpoint_parallel(
    pool: &rayon::ThreadPool,
    abc: &Abc,
    irs: &[IrMethod],
    names: &[Option<ClassName>],
    sites: &[Option<DefinitionSite>],
    excisable: &[bool],
    body_of: &[Option<usize>],
    keep_class: &mut [bool],
    keep_method: &mut [bool],
) {
    let nclass = abc.classes.len();
    loop {
        let (script_d, class_d, method_d) = pool.install(|| {
            use rayon::prelude::*;
            let script_d: Vec<Deltas> = abc
                .scripts
                .par_iter()
                .map(|s| script_deltas(abc, names, excisable, keep_class, keep_method, s))
                .collect();
            let class_d: Vec<Deltas> = (0..nclass)
                .into_par_iter()
                .map(|c| class_deltas(abc, names, excisable, keep_class, keep_method, c))
                .collect();
            let method_d: Vec<Deltas> = (0..abc.methods.len())
                .into_par_iter()
                .map(|m| {
                    method_deltas(
                        abc,
                        irs,
                        names,
                        sites,
                        excisable,
                        body_of,
                        keep_class,
                        keep_method,
                        m,
                    )
                })
                .collect();
            (script_d, class_d, method_d)
        });
        let mut changed = false;
        for (classes, methods) in script_d.into_iter().chain(class_d).chain(method_d) {
            for c in classes {
                let at = c as usize;
                if at < keep_class.len() && !keep_class[at] {
                    keep_class[at] = true;
                    changed = true;
                }
            }
            for m in methods {
                let at = m as usize;
                if at < keep_method.len() && !keep_method[at] {
                    keep_method[at] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Parallel phases after the serial prelude (names already
/// built). `None` = pool-build failure (caller falls back to
/// the exact serial remainder; nothing observable happened).
pub(super) fn analyze_parallel(
    abc: &Abc,
    irs: &[IrMethod],
    names: &[Option<ClassName>],
    roots: &[String],
    jobs: usize,
) -> Option<ShakeDecision> {
    let nclass = abc.classes.len();
    if nclass <= 1 {
        return None;
    }
    let pool = crate::merge::cached_pool(jobs.min(nclass))?;
    let phase1: Vec<(Option<&'static str>, Option<DefinitionSite>)> = pool.install(|| {
        use rayon::prelude::*;
        (0..nclass)
            .into_par_iter()
            .map(|c| per_class(abc, irs, c, names[c].as_ref()))
            .collect()
    });
    let mut keep_class = vec![false; nclass];
    let mut sites: Vec<Option<DefinitionSite>> = vec![None; nclass];
    let mut blocked: Vec<(u32, &'static str)> = Vec::new();
    for (c, (reason, site)) in phase1.into_iter().enumerate() {
        if let Some(reason) = reason {
            keep_class[c] = true;
            blocked.push((u32::try_from(c).unwrap_or(u32::MAX), reason));
        }
        sites[c] = site;
    }
    let rooted: Vec<bool> = pool.install(|| {
        use rayon::prelude::*;
        names
            .par_iter()
            .map(|name| {
                name.as_ref()
                    .is_some_and(|n| roots.iter().any(|r| root_matches(r, n)))
            })
            .collect()
    });
    for (c, is_root) in rooted.into_iter().enumerate() {
        if is_root {
            keep_class[c] = true;
        }
    }
    let mut keep_method = vec![false; abc.methods.len()];
    let body_of: Vec<Option<usize>> = pool.install(|| {
        use rayon::prelude::*;
        (0..abc.methods.len())
            .into_par_iter()
            .map(|m| {
                abc.bodies
                    .iter()
                    .position(|b| b.method == u32::try_from(m).unwrap_or(u32::MAX))
            })
            .collect()
    });
    let excisable: Vec<bool> = sites.iter().map(Option::is_some).collect();
    for s in &abc.scripts {
        keep_method[s.init_method as usize] = true;
    }
    fixpoint_parallel(
        &pool,
        abc,
        irs,
        names,
        &sites,
        &excisable,
        &body_of,
        &mut keep_class,
        &mut keep_method,
    );
    Some(super::reach::finish_plan(
        &sites,
        &keep_class,
        &keep_method,
        blocked,
    ))
}
