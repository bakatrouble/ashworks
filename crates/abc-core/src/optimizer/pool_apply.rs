//! Pool-cleanup application: remap every enumerated index site
//! through a [`super::pool::PoolPlan`], rebuild the pool with only
//! the live entries (values verbatim, sub-references remapped), and
//! hand back a self-consistent `(Abc, Vec<IrMethod>)` pair. Any
//! unmapped reference is a bounded error; the caller
//! (`super::file`) falls back whole-file to unchanged bytes.
//!
//! The remap walks exactly the sites `super::pool::analyze`
//! enumerates, so a live reference always has a map entry; a
//! reference without one means the two walks drifted, which is an
//! error here rather than a partial remap. Structured body `code`
//! bytes are left as-is (the IRs are authoritative; the file
//! pipeline re-emits bodies from them, as in tree shaking).

use crate::constant_pool::{ConstantPool, Multiname};
use crate::model::{Abc, Trait};
use crate::verify::MethodBody;

use super::file::{apply_emitted, emit_verified};
use super::ir::{IrError, IrMethod};
use super::pool::{Family, PoolDecision, PoolPlan};
use super::pool_live::default_value_family;
use super::reach::SKIP_CANDIDATE_REJECTED;

/// Result of applying a plan: the rewritten file model and its IR
/// bodies (aligned with `Abc::bodies`).
pub struct AppliedPool {
    pub abc: Abc,
    pub irs: Vec<IrMethod>,
}

pub(super) fn remap(
    plan: &PoolPlan,
    family: Family,
    index: u32,
    what: &str,
) -> Result<u32, IrError> {
    if index == 0 {
        return Ok(0);
    }
    match plan.maps.get(family).get(index as usize) {
        Some(&Some(new)) => Ok(new),
        _ => Err(IrError::File(format!(
            "pool-cleanup: {what} index {index} has no live remap"
        ))),
    }
}

fn remap_default(plan: &PoolPlan, value: u32, kind: u8, what: &str) -> Result<u32, IrError> {
    if value == 0 {
        return Ok(0);
    }
    let family = default_value_family(value, kind)
        .map_err(|reason| IrError::File(reason.to_string()))?
        .ok_or_else(|| IrError::File(format!("pool-cleanup: {what} passthrough kind")));
    let family = family?;
    remap(plan, family, value, what)
}

fn remap_trait(plan: &PoolPlan, t: &mut Trait) -> Result<(), IrError> {
    t.name = crate::model::MultinameIdx(remap(plan, Family::Mn, t.name.raw(), "trait name")?);
    if matches!(t.wire_tag(), 0 | 6) {
        t.target = remap(plan, Family::Mn, t.target, "trait type")?;
        t.value.index = remap_default(plan, t.value.index, t.value.kind, "trait default")?;
    }
    Ok(())
}

fn rebuild_simple<T: Clone>(old: &[T], map: &[Option<u32>]) -> Vec<T> {
    if old.is_empty() {
        return Vec::new();
    }
    let mut out = vec![old[0].clone()];
    for (i, value) in old.iter().enumerate().skip(1) {
        if map.get(i).is_some_and(Option::is_some) {
            out.push(value.clone());
        }
    }
    out
}

fn rebuild_pool(pool: &ConstantPool, plan: &PoolPlan) -> Result<ConstantPool, IrError> {
    let get = |family: Family| plan.maps.get(family);
    let mut namespaces = Vec::new();
    if !pool.namespaces.is_empty() {
        namespaces.push(pool.namespaces[0]);
        for (i, &(kind, name)) in pool.namespaces.iter().enumerate().skip(1) {
            if get(Family::Ns).get(i).is_some_and(Option::is_some) {
                namespaces.push((kind, remap(plan, Family::Str, name, "namespace name")?));
            }
        }
    }
    let mut ns_sets = Vec::new();
    if !pool.ns_sets.is_empty() {
        ns_sets.push(pool.ns_sets[0].clone());
        for (i, set) in pool.ns_sets.iter().enumerate().skip(1) {
            if get(Family::NsSet).get(i).is_some_and(Option::is_some) {
                let mut out = Vec::with_capacity(set.len());
                for &ns in set {
                    out.push(remap(plan, Family::Ns, ns, "ns-set member")?);
                }
                ns_sets.push(out);
            }
        }
    }
    let mut multinames = Vec::new();
    if !pool.multinames.is_empty() {
        multinames.push(pool.multinames[0].clone());
        for (i, mn) in pool.multinames.iter().enumerate().skip(1) {
            if get(Family::Mn).get(i).is_none_or(Option::is_none) {
                continue;
            }
            multinames.push(match mn {
                Multiname::QName { ns, name } => Multiname::QName {
                    ns: remap(plan, Family::Ns, *ns, "multiname namespace")?,
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                },
                Multiname::QNameA { ns, name } => Multiname::QNameA {
                    ns: remap(plan, Family::Ns, *ns, "multiname namespace")?,
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                },
                Multiname::RTQName { name } => Multiname::RTQName {
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                },
                Multiname::RTQNameA { name } => Multiname::RTQNameA {
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                },
                Multiname::RTQNameL => Multiname::RTQNameL,
                Multiname::RTQNameLA => Multiname::RTQNameLA,
                Multiname::Multiname { name, ns_set } => Multiname::Multiname {
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                    ns_set: remap(plan, Family::NsSet, *ns_set, "multiname ns-set")?,
                },
                Multiname::MultinameA { name, ns_set } => Multiname::MultinameA {
                    name: remap(plan, Family::Str, *name, "multiname name")?,
                    ns_set: remap(plan, Family::NsSet, *ns_set, "multiname ns-set")?,
                },
                Multiname::MultinameL { ns_set } => Multiname::MultinameL {
                    ns_set: remap(plan, Family::NsSet, *ns_set, "multiname ns-set")?,
                },
                Multiname::MultinameLA { ns_set } => Multiname::MultinameLA {
                    ns_set: remap(plan, Family::NsSet, *ns_set, "multiname ns-set")?,
                },
                Multiname::TypeName { name, params } => {
                    let mut out = Vec::with_capacity(params.len());
                    for &p in params {
                        out.push(remap(plan, Family::Mn, p, "typename param")?);
                    }
                    Multiname::TypeName {
                        name: remap(plan, Family::Mn, *name, "typename base")?,
                        params: out,
                    }
                }
            });
        }
    }
    Ok(ConstantPool {
        ints: rebuild_simple(&pool.ints, get(Family::Int)),
        uints: rebuild_simple(&pool.uints, get(Family::Uint)),
        doubles: rebuild_simple(&pool.doubles, get(Family::Double)),
        decimals: pool
            .decimals
            .as_ref()
            .map(|d| rebuild_simple(d, get(Family::Decimal))),
        strings: rebuild_simple(&pool.strings, get(Family::Str)),
        namespaces,
        ns_sets,
        multinames,
    })
}

fn remap_methods_metadata(plan: &PoolPlan, out: &mut Abc) -> Result<(), IrError> {
    for m in &mut out.methods {
        m.return_type = crate::model::MultinameIdx(remap(
            plan,
            Family::Mn,
            m.return_type.raw(),
            "method return type",
        )?);
        for p in &mut m.params {
            *p = crate::model::MultinameIdx(remap(plan, Family::Mn, p.raw(), "method param type")?);
        }
        m.name = crate::model::StringIdx(remap(plan, Family::Str, m.name.raw(), "method name")?);
        for opt in &mut m.optional {
            opt.index = remap_default(plan, opt.index, opt.kind, "method default")?;
        }
        for name in &mut m.param_names {
            *name = crate::model::StringIdx(remap(plan, Family::Str, name.raw(), "param name")?);
        }
    }
    for md in &mut out.metadata {
        md.name =
            crate::model::StringIdx(remap(plan, Family::Str, md.name.raw(), "metadata name")?);
        for k in &mut md.keys {
            *k = crate::model::StringIdx(remap(plan, Family::Str, k.raw(), "metadata key")?);
        }
        for v in &mut md.values {
            *v = crate::model::StringIdx(remap(plan, Family::Str, v.raw(), "metadata value")?);
        }
    }
    Ok(())
}

fn remap_unified(plan: &PoolPlan, out: &mut Abc) -> Result<(), IrError> {
    remap_methods_metadata(plan, out)?;
    for inst in &mut out.instances {
        inst.name =
            crate::model::MultinameIdx(remap(plan, Family::Mn, inst.name.raw(), "instance name")?);
        inst.super_name = crate::model::MultinameIdx(remap(
            plan,
            Family::Mn,
            inst.super_name.raw(),
            "instance super",
        )?);
        if inst.has_protected_ns {
            inst.protected_ns = crate::model::NsIdx(remap(
                plan,
                Family::Ns,
                inst.protected_ns.raw(),
                "protected namespace",
            )?);
        }
        for iface in &mut inst.interfaces {
            *iface = crate::model::MultinameIdx(remap(plan, Family::Mn, iface.raw(), "interface")?);
        }
        for t in &mut inst.traits {
            remap_trait(plan, t)?;
        }
    }
    for cls in &mut out.classes {
        for t in &mut cls.traits {
            remap_trait(plan, t)?;
        }
    }
    for script in &mut out.scripts {
        for t in &mut script.traits {
            remap_trait(plan, t)?;
        }
    }
    for body in &mut out.bodies {
        for e in &mut body.exceptions {
            e.type_name = crate::model::MultinameIdx(remap(
                plan,
                Family::Mn,
                e.type_name.raw(),
                "exception type",
            )?);
            e.variable_name = crate::model::MultinameIdx(remap(
                plan,
                Family::Mn,
                e.variable_name.raw(),
                "exception variable",
            )?);
        }
        for t in &mut body.traits {
            remap_trait(plan, t)?;
        }
    }
    Ok(())
}

/// Apply `plan` (from [`super::pool_live::analyze`]) to `(abc, irs)`.
/// `irs` must align with `abc.bodies` (the `decode_abc_ir` pair).
pub fn apply(abc: &Abc, irs: &[IrMethod], plan: &PoolPlan) -> Result<AppliedPool, IrError> {
    apply_with_jobs(abc, irs, plan, 1)
}

/// [`apply`] with a worker cap for the per-body IR remap
/// (slice 19); unified remap and pool rebuild stay serial.
fn apply_with_jobs(
    abc: &Abc,
    irs: &[IrMethod],
    plan: &PoolPlan,
    jobs: usize,
) -> Result<AppliedPool, IrError> {
    let mut out = abc.clone();
    remap_unified(plan, &mut out)?;
    out.pool = rebuild_pool(&abc.pool, plan)?;
    let new_irs = super::pipeline::pool_remap_irs_with_jobs(plan, abc.minor, irs, jobs)?;
    Ok(AppliedPool {
        abc: out,
        irs: new_irs,
    })
}

/// Outcome of the file-level pool-cleanup post-step.
pub enum PoolCleanupOutcome {
    /// Cleanup ran and removed nothing: bytes are already correct.
    Unchanged,
    /// Cleanup declined whole-file (bounded reason in the payload).
    Skipped(&'static str),
    /// Cleanup removed entries; payload is the re-emitted,
    /// whole-file-verified output.
    Applied { bytes: Vec<u8>, removed: u32 },
}

/// Pool-cleanup post-step over already-encoded pipeline output:
/// decode, analyze, apply, then re-emit every body identity-style
/// against the cleaned pool, encode, and verify the whole file.
/// Any failure is a bounded skip — the caller keeps the input bytes.
#[must_use]
pub fn cleanup_output(bytes: &[u8]) -> PoolCleanupOutcome {
    cleanup_output_with_jobs(bytes, 1)
}

/// [`cleanup_output`] with a worker cap (slice 19) for its
/// per-body internals: IR decode (slice-18 mechanism), IR
/// remap, and identity re-emit precompute on the resolved
/// pool at every `jobs` and collect in body order. Liveness analysis,
/// unified remap/pool rebuild, encode and whole-file
/// verify stay serial; every failure collapses to the same
/// bounded skip as serial.
#[must_use]
pub fn cleanup_output_with_jobs(bytes: &[u8], jobs: usize) -> PoolCleanupOutcome {
    let Ok((abc, irs)) = super::file::decode_abc_ir_with_jobs(bytes, jobs) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    let plan = match super::pool_live::analyze(&abc, &irs) {
        PoolDecision::Skip(reason) => return PoolCleanupOutcome::Skipped(reason),
        PoolDecision::Plan(plan) => plan,
    };
    if plan.entries_removed == 0 {
        return PoolCleanupOutcome::Unchanged;
    }
    let Ok(applied) = apply_with_jobs(&abc, &irs, &plan, jobs) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    let mut new_abc = applied.abc;
    let Ok(emitteds) = emit_bodies(&new_abc, &applied.irs, jobs) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    for (i, emitted) in emitteds.into_iter().enumerate() {
        if apply_emitted(&mut new_abc, i, emitted).is_err() {
            return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
        }
    }
    let Ok(out) = crate::model::encode(&new_abc) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    match crate::verify::verify_abc(&out) {
        Ok(report) if report.is_ok() => PoolCleanupOutcome::Applied {
            bytes: out,
            removed: plan.entries_removed,
        },
        _ => PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED),
    }
}

/// Emit+verify every body against the cleaned pool (slice 19;
/// moved from `super::pipeline` for the layout cap): on the
/// resolved pool at every `jobs`, collect in body order, first
/// error in body order — the caller collapses any error to
/// the same bounded skip (FLEX-253: always pool).
pub(super) fn emit_bodies(
    new_abc: &Abc,
    irs: &[IrMethod],
    jobs: usize,
) -> Result<Vec<MethodBody>, IrError> {
    let pool = crate::merge::resolve_pool(jobs, irs.len());
    let results: Vec<Result<MethodBody, IrError>> = pool.install(|| {
        use rayon::prelude::*;
        let pool_ref = &new_abc.pool;
        irs.par_iter()
            .enumerate()
            .map(|(i, ir)| emit_verified(pool_ref, new_abc, ir, i))
            .collect()
    });
    let mut out = Vec::with_capacity(results.len());
    for result in results {
        out.push(result?);
    }
    Ok(out)
}
