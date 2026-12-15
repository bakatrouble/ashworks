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
use crate::structured::{Abc, Trait, encode_abc};
use crate::verify::tables::{Form, spec};

use super::analysis::validate;
use super::file::{apply_emitted, decode_abc_ir, emit_verified};
use super::ir::{IrError, IrMethod};
use super::pool::{Family, PoolDecision, PoolPlan};
use super::pool_live::{body_pool_family, default_value_family};
use super::reach::SKIP_CANDIDATE_REJECTED;

/// Result of applying a plan: the rewritten file model and its IR
/// bodies (aligned with `Abc::bodies`).
pub struct AppliedPool {
    pub abc: Abc,
    pub irs: Vec<IrMethod>,
}

fn remap(plan: &PoolPlan, family: Family, index: u32, what: &str) -> Result<u32, IrError> {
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
    t.name = remap(plan, Family::Mn, t.name, "trait name")?;
    if matches!(t.tag(), 0 | 6) {
        t.type_or_target = remap(plan, Family::Mn, t.type_or_target, "trait type")?;
        t.value = remap_default(plan, t.value, t.value_kind, "trait default")?;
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
        m.return_type = remap(plan, Family::Mn, m.return_type, "method return type")?;
        for p in &mut m.params {
            *p = remap(plan, Family::Mn, *p, "method param type")?;
        }
        m.name = remap(plan, Family::Str, m.name, "method name")?;
        for opt in &mut m.optional {
            opt.0 = remap_default(plan, opt.0, opt.1, "method default")?;
        }
        for name in &mut m.param_names {
            *name = remap(plan, Family::Str, *name, "param name")?;
        }
    }
    for md in &mut out.metadata {
        md.name = remap(plan, Family::Str, md.name, "metadata name")?;
        for k in &mut md.keys {
            *k = remap(plan, Family::Str, *k, "metadata key")?;
        }
        for v in &mut md.values {
            *v = remap(plan, Family::Str, *v, "metadata value")?;
        }
    }
    Ok(())
}

fn remap_structured(plan: &PoolPlan, out: &mut Abc) -> Result<(), IrError> {
    remap_methods_metadata(plan, out)?;
    for inst in &mut out.instances {
        inst.name = remap(plan, Family::Mn, inst.name, "instance name")?;
        inst.super_name = remap(plan, Family::Mn, inst.super_name, "instance super")?;
        if inst.has_protected_ns {
            inst.protected_ns = remap(plan, Family::Ns, inst.protected_ns, "protected namespace")?;
        }
        for iface in &mut inst.interfaces {
            *iface = remap(plan, Family::Mn, *iface, "interface")?;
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
            e.type_name = remap(plan, Family::Mn, e.type_name, "exception type")?;
            e.variable_name = remap(plan, Family::Mn, e.variable_name, "exception variable")?;
        }
        for t in &mut body.traits {
            remap_trait(plan, t)?;
        }
    }
    Ok(())
}

fn remap_irs(plan: &PoolPlan, minor: u16, irs: &[IrMethod]) -> Result<Vec<IrMethod>, IrError> {
    let mut new_irs = irs.to_vec();
    for ir in &mut new_irs {
        for e in &mut ir.exceptions {
            e.type_name = remap(plan, Family::Mn, e.type_name, "exception type")?;
            e.name = remap(plan, Family::Mn, e.name, "exception variable")?;
        }
        for ins in &mut ir.instrs {
            let family =
                body_pool_family(ins, minor).map_err(|reason| IrError::File(reason.to_string()))?;
            let Some(family) = family else { continue };
            if spec(ins.op).is_some_and(|sp| sp.form == Form::Debug) {
                if let Some(d) = &mut ins.debug {
                    d.name = remap(plan, Family::Str, d.name, "debug name")?;
                }
            } else if let Some(first) = ins.operands.first_mut() {
                *first = remap(plan, family, *first, "code operand")?;
            }
        }
        validate(ir)?;
    }
    Ok(new_irs)
}

/// Apply `plan` (from [`super::pool_live::analyze`]) to `(abc, irs)`.
/// `irs` must align with `abc.bodies` (the `decode_abc_ir` pair).
pub fn apply(abc: &Abc, irs: &[IrMethod], plan: &PoolPlan) -> Result<AppliedPool, IrError> {
    let mut out = abc.clone();
    remap_structured(plan, &mut out)?;
    out.pool = rebuild_pool(&abc.pool, plan)?;
    let new_irs = remap_irs(plan, abc.minor, irs)?;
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
    let Ok((abc, irs)) = decode_abc_ir(bytes) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    let plan = match super::pool_live::analyze(&abc, &irs) {
        PoolDecision::Skip(reason) => return PoolCleanupOutcome::Skipped(reason),
        PoolDecision::Plan(plan) => plan,
    };
    if plan.entries_removed == 0 {
        return PoolCleanupOutcome::Unchanged;
    }
    let Ok(applied) = apply(&abc, &irs, &plan) else {
        return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
    };
    let mut new_abc = applied.abc;
    let mut emitteds = Vec::with_capacity(applied.irs.len());
    {
        let pool = &new_abc.pool;
        for (i, ir) in applied.irs.iter().enumerate() {
            match emit_verified(pool, &new_abc, ir, i) {
                Ok(emitted) => emitteds.push(emitted),
                Err(_) => return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED),
            }
        }
    }
    for (i, emitted) in emitteds.into_iter().enumerate() {
        if apply_emitted(&mut new_abc, i, emitted).is_err() {
            return PoolCleanupOutcome::Skipped(SKIP_CANDIDATE_REJECTED);
        }
    }
    let Ok(out) = encode_abc(&new_abc) else {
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
