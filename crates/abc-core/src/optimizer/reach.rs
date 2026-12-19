//! Stage 5 reachability analysis for tree shaking (see
//! `docs/workflow/optimizer-stage5.md` for the root/hazard model).
//!
//! The analysis is deliberately conservative and whole-file: it
//! either proves a closed set of classes unreachable (returned as a
//! [`TreeShakePlan`]) or declines the whole file with a bounded
//! [`ShakeDecision::Skip`] reason. Callers must apply the plan
//! all-or-nothing ([`super::treeshake`]) and fall back to unchanged
//! bytes on any failure.

use crate::model::Abc;
use crate::op::{OP_CALLSTATIC, OP_NEWCLASS, OP_NEWFUNCTION};
use crate::verify::tables::{PoolKind, spec};

use super::ir::IrMethod;
use super::reach_keep::trait_keeps;
use super::reach_names::{
    ClassName, class_name, name_referenced_by_string, ref_matches, root_matches,
};
use super::reach_site::{
    definition_site, hazard_skip, refs_in_bounds, trivial_cinit, used_multinames,
};

/// Bounded skip reasons (stable strings for `OptimizeSkip::PassSkipped`).
pub const SKIP_NO_ROOTS: &str = "tree-shaking requires closed-world roots";
pub const SKIP_LOOKUP: &str = "dynamic definition lookup present";
pub const SKIP_LOADER: &str = "externally loaded code may share the domain";
pub const SKIP_RUNTIME_NAME: &str = "runtime-named property lookup present";
pub const SKIP_DANGLING: &str = "dangling method/class reference";
pub const SKIP_BODY_TABLE: &str = "body table mismatch";
pub const SKIP_OVERLAP: &str = "overlapping definition windows unsupported";
pub const SKIP_CANDIDATE_REJECTED: &str =
    "removal candidate rejected at emit/verify; file unchanged";
/// Stage 5b movie-shape blocks: the SWF/movie around this ABC is
/// provably not a closed world, so no roots are passed at all
/// (see `docs/workflow/optimizer-stage5b.md`).
pub const SKIP_NOT_CLOSED_RSL: &str = "movie is not a closed world: dynamic RSL loading present";
pub const SKIP_NOT_CLOSED_LOADER: &str = "movie is not a closed world: loader frame present";
pub const SKIP_NOT_CLOSED_REGISTRATION: &str =
    "movie is not a closed world: timeline registration present";
pub const SKIP_NOT_CLOSED_EXTRA_FRAMES: &str =
    "movie is not a closed world: extra frame entries present";
pub const SKIP_NOT_CLOSED_MULTI_UNIT: &str = "movie is not a closed world: multiple ABC units";
pub const SKIP_NOT_CLOSED_NO_DOCUMENT: &str = "movie is not a closed world: no document class root";

/* Per-candidate block reasons (candidate kept, others may still go). */
pub const BLOCK_CINIT: &str = "class initializer is not provably effect-free";
pub const BLOCK_DEFINITION: &str = "class definition site unsupported";
pub const BLOCK_PLACEHOLDER: &str = "placeholder class definition";
pub const BLOCK_PATTERN: &str = "script definition pattern unsupported";
pub const BLOCK_NAME_STRING: &str = "class name referenced by string";
pub const BLOCK_NAME: &str = "unresolvable class name";

/// One provable script-level class definition: the
/// `newclass … initproperty` dance window `[start, end]` inside
/// `body` (an index into `Abc::bodies` / the paired IR list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefinitionSite {
    pub class: u32,
    pub script: usize,
    pub trait_pos: usize,
    pub body: usize,
    pub start: usize,
    pub end: usize,
}

/// A proven removal set: classes (instance/class pairs) and the
/// methods only they referenced. Scripts are never removed.
/// `blocked` records, in class-index order, every candidate class
/// kept by a per-candidate block (see the `BLOCK_*` reasons) —
/// recorded for reporting, never silent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeShakePlan {
    pub remove_classes: Vec<u32>,
    pub remove_methods: Vec<u32>,
    pub sites: Vec<DefinitionSite>,
    pub blocked: Vec<(u32, &'static str)>,
}

/// Analysis outcome: removable set, or a bounded whole-file skip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShakeDecision {
    Plan(TreeShakePlan),
    Skip(&'static str),
}

/// Plan tail shared by the serial and parallel paths:
/// removal lists in index order, sites sorted by
/// (body, start) with the overlap decline.
pub(super) fn finish_plan(
    sites: &[Option<DefinitionSite>],
    keep_class: &[bool],
    keep_method: &[bool],
    blocked: Vec<(u32, &'static str)>,
) -> ShakeDecision {
    let remove_classes: Vec<u32> = (0..keep_class.len())
        .filter(|&c| !keep_class[c])
        .map(|c| u32::try_from(c).unwrap_or(u32::MAX))
        .collect();
    // Overlapping windows (same script-init body) cannot be excised
    // blindly; decline the whole file rather than guess.
    let mut plan_sites: Vec<DefinitionSite> = Vec::new();
    for &c in &remove_classes {
        match sites[c as usize] {
            Some(site) => plan_sites.push(site),
            None => return ShakeDecision::Skip(BLOCK_DEFINITION),
        }
    }
    plan_sites.sort_by_key(|s| (s.body, s.start));
    for w in plan_sites.windows(2) {
        if w[0].body == w[1].body && w[1].start <= w[0].end {
            return ShakeDecision::Skip(SKIP_OVERLAP);
        }
    }
    let remove_methods: Vec<u32> = (0..keep_method.len())
        .filter(|&m| !keep_method[m])
        .map(|m| u32::try_from(m).unwrap_or(u32::MAX))
        .collect();
    ShakeDecision::Plan(TreeShakePlan {
        remove_classes,
        remove_methods,
        sites: plan_sites,
        blocked,
    })
}

/// Whole-file reachability decision (see module doc).
#[must_use]
pub fn analyze(abc: &Abc, irs: &[IrMethod], roots: Option<&[String]>) -> ShakeDecision {
    analyze_with_jobs(abc, irs, roots, 1)
}

/// [`analyze`] with a worker cap (slice 20): the
/// per-candidate phase, roots seeding, body-table build and
/// keep fixpoint run as parallel delta iterations on the
/// resolved pool at every `jobs` (`1` = pool of one worker;
/// see `super::reach_par` — monotone transfers, unique least
/// fixpoint, identical plan/report). The hazard/bounds
/// prelude stays serial in both paths; the `nclass <= 1`
/// remainder below runs on the resolved pool (FLEX-253:
/// always pool, never inline).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one whole-file keep fixpoint: seeding, trait/signature/body scans share the keep sets"
)]
#[must_use]
pub fn analyze_with_jobs(
    abc: &Abc,
    irs: &[IrMethod],
    roots: Option<&[String]>,
    jobs: usize,
) -> ShakeDecision {
    if irs.len() != abc.bodies.len() || abc.instances.len() != abc.classes.len() {
        return ShakeDecision::Skip(SKIP_BODY_TABLE);
    }
    let Some(roots) = roots else {
        return ShakeDecision::Skip(SKIP_NO_ROOTS);
    };
    let used = used_multinames(abc, irs);
    if let Some(reason) = hazard_skip(&abc.pool, &used) {
        return ShakeDecision::Skip(reason);
    }
    if !refs_in_bounds(abc) {
        return ShakeDecision::Skip(SKIP_DANGLING);
    }
    let nclass = abc.classes.len();
    let names: Vec<Option<ClassName>> = abc
        .instances
        .iter()
        .map(|i| class_name(&abc.pool, i.name.raw()))
        .collect();
    if let Some(decision) = super::reach_par::analyze_parallel(abc, irs, &names, roots, jobs) {
        return decision;
    }
    // FLEX-253: the serial keep fixpoint below runs on the
    // resolved pool (never inline).
    let pool = crate::merge::resolve_pool(jobs, nclass);
    pool.install(move || {
        // Per-candidate blocks, decided before closure so a blocked
        // class roots its whole reference subtree.
        let mut keep_class = vec![false; nclass];
        let mut sites: Vec<Option<DefinitionSite>> = vec![None; nclass];
        let mut blocked: Vec<(u32, &'static str)> = Vec::new();
        {
            let mut block = |c: usize, reason: &'static str| {
                keep_class[c] = true;
                blocked.push((u32::try_from(c).unwrap_or(u32::MAX), reason));
            };
            for c in 0..nclass {
                let idx = u32::try_from(c).unwrap_or(u32::MAX);
                let Some(name) = &names[c] else {
                    block(c, BLOCK_NAME);
                    continue;
                };
                if !trivial_cinit(abc, irs, c) {
                    block(c, BLOCK_CINIT);
                    continue;
                }
                if name_referenced_by_string(&abc.pool, name) {
                    block(c, BLOCK_NAME_STRING);
                    continue;
                }
                match definition_site(abc, irs, idx) {
                    Ok(site) => sites[c] = Some(site),
                    Err(reason) => block(c, reason),
                }
            }
        }
        for (c, name) in names.iter().enumerate() {
            if name
                .as_ref()
                .is_some_and(|n| roots.iter().any(|r| root_matches(r, n)))
            {
                keep_class[c] = true;
            }
        }
        let mut keep_method = vec![false; abc.methods.len()];
        let body_of: Vec<Option<usize>> = (0..abc.methods.len())
            .map(|m| {
                abc.bodies
                    .iter()
                    .position(|b| b.method == u32::try_from(m).unwrap_or(u32::MAX))
            })
            .collect();

        // `excisable[c]`: class `c` has a proven script definition site.
        // A script's own class trait (and its script-init's `newclass`)
        // must not root such a class — that definition is exactly what
        // removal excises. Every other reference still keeps it.
        let excisable: Vec<bool> = sites.iter().map(Option::is_some).collect();

        for s in &abc.scripts {
            keep_method[s.init_method.get()] = true;
        }
        loop {
            let mut changed = false;
            for s in &abc.scripts {
                for t in &s.traits {
                    changed |= trait_keeps(
                        &abc.pool,
                        &names,
                        &excisable,
                        true,
                        &mut keep_class,
                        &mut keep_method,
                        t,
                    );
                }
            }
            for (c, inst) in abc.instances.iter().enumerate() {
                if !keep_class[c] {
                    continue;
                }
                for m in [inst.init_method, abc.classes[c].init_method] {
                    if !keep_method[m.get()] {
                        keep_method[m.get()] = true;
                        changed = true;
                    }
                }
                for t in inst.traits.iter().chain(&abc.classes[c].traits) {
                    changed |= trait_keeps(
                        &abc.pool,
                        &names,
                        &excisable,
                        false,
                        &mut keep_class,
                        &mut keep_method,
                        t,
                    );
                }
                for r in std::iter::once(inst.super_name).chain(inst.interfaces.iter().copied()) {
                    for (k, name) in names.iter().enumerate() {
                        if !keep_class[k]
                            && name
                                .as_ref()
                                .is_some_and(|n| ref_matches(&abc.pool, r.raw(), n))
                        {
                            keep_class[k] = true;
                            changed = true;
                        }
                    }
                }
            }
            for (m, meth) in abc.methods.iter().enumerate() {
                if !keep_method[m] {
                    continue;
                }
                for r in std::iter::once(meth.return_type).chain(meth.params.iter().copied()) {
                    for (k, name) in names.iter().enumerate() {
                        if !keep_class[k]
                            && name
                                .as_ref()
                                .is_some_and(|n| ref_matches(&abc.pool, r.raw(), n))
                        {
                            keep_class[k] = true;
                            changed = true;
                        }
                    }
                }
                let Some(bi) = body_of[m] else { continue };
                let ir = &irs[bi];
                for (ii, ins) in ir.instrs.iter().enumerate() {
                    match ins.op {
                        OP_NEWCLASS => {
                            let c = ins.a() as usize;
                            // The defining script-init's own `newclass`
                            // (inside the proven window) does not root an
                            // excisable candidate; any other `newclass` does.
                            let own_definition =
                                sites.get(c).copied().flatten().is_some_and(|site| {
                                    site.body == bi && ii >= site.start && ii <= site.end
                                });
                            if c < nclass && !own_definition && !keep_class[c] {
                                keep_class[c] = true;
                                changed = true;
                            }
                        }
                        OP_NEWFUNCTION | OP_CALLSTATIC => {
                            let t = ins.a() as usize;
                            if t < keep_method.len() && !keep_method[t] {
                                keep_method[t] = true;
                                changed = true;
                            }
                        }
                        _ => {}
                    }
                    if spec(ins.op).is_some_and(|sp| sp.pool == Some(PoolKind::Multiname)) {
                        for (k, name) in names.iter().enumerate() {
                            // Multinames inside a class's own definition
                            // window (its dance `initproperty`, base
                            // resolutions) do not root that class.
                            let in_window = sites.get(k).copied().flatten().is_some_and(|site| {
                                site.body == bi && ii >= site.start && ii <= site.end
                            });
                            if !in_window
                                && !keep_class[k]
                                && name
                                    .as_ref()
                                    .is_some_and(|n| ref_matches(&abc.pool, ins.a(), n))
                            {
                                keep_class[k] = true;
                                changed = true;
                            }
                        }
                    }
                }
                for e in &abc.bodies[bi].exceptions {
                    for (k, name) in names.iter().enumerate() {
                        if !keep_class[k]
                            && name
                                .as_ref()
                                .is_some_and(|n| ref_matches(&abc.pool, e.type_name.raw(), n))
                        {
                            keep_class[k] = true;
                            changed = true;
                        }
                    }
                }
                for t in &abc.bodies[bi].traits {
                    changed |= trait_keeps(
                        &abc.pool,
                        &names,
                        &excisable,
                        false,
                        &mut keep_class,
                        &mut keep_method,
                        t,
                    );
                }
            }
            if !changed {
                break;
            }
        }

        finish_plan(&sites, &keep_class, &keep_method, blocked)
    })
}
