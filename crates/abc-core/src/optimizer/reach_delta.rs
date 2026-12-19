//! Slice 20: delta shard transfers for the parallel reach
//! fixpoint (see `super::reach_par`). Each shard fn mirrors
//! one serial transfer in `super::reach` against a keep
//! snapshot and records newly-kept indices; the driver
//! unions them (monotone transfers - unique least fixpoint).

use crate::constant_pool::ConstantPool;
use crate::model::{Abc, Trait};
use crate::op::{OP_CALLSTATIC, OP_NEWCLASS, OP_NEWFUNCTION};
use crate::verify::tables::{PoolKind, spec};

use super::ir::IrMethod;
use super::reach::DefinitionSite;
use super::reach_names::{ClassName, ref_matches};

/// New keeps found by one shard: (classes, methods).
pub(super) type Deltas = (Vec<u32>, Vec<u32>);

/// Push every not-yet-kept class whose name matches `r`.
/// With `window = (body, instr)`, classes whose own
/// definition window contains that instruction are exempt
/// (the serial in-window rule for multiname edges).
#[allow(
    clippy::too_many_arguments,
    reason = "one name-match scan: pool/names/statics + snapshot + accumulator"
)]
pub(super) fn push_matches(
    pool: &ConstantPool,
    names: &[Option<ClassName>],
    sites: Option<&[Option<DefinitionSite>]>,
    window: Option<(usize, usize)>,
    keep_class: &[bool],
    r: u32,
    out: &mut Vec<u32>,
) {
    for (k, name) in names.iter().enumerate() {
        if keep_class[k] {
            continue;
        }
        if let (Some(sites), Some((bi, ii))) = (sites, window)
            && sites
                .get(k)
                .copied()
                .flatten()
                .is_some_and(|site| site.body == bi && ii >= site.start && ii <= site.end)
        {
            continue;
        }
        if name.as_ref().is_some_and(|n| ref_matches(pool, r, n)) {
            out.push(u32::try_from(k).unwrap_or(u32::MAX));
        }
    }
}

/// Delta form of the serial `trait_keeps`: same conditions
/// against the keep snapshot, recording newly-kept indices
/// instead of mutating.
#[allow(
    clippy::too_many_arguments,
    reason = "one trait transfer: shared statics + snapshot + accumulator, mirrors trait_keeps"
)]
pub(super) fn trait_deltas(
    pool: &ConstantPool,
    names: &[Option<ClassName>],
    excisable: &[bool],
    script_level: bool,
    keep_class: &[bool],
    keep_method: &[bool],
    t: &Trait,
    out: &mut Deltas,
) {
    match t.wire_tag() {
        1..=3 | 5 => {
            let m = t.target as usize;
            if !keep_method[m] {
                out.1.push(u32::try_from(m).unwrap_or(u32::MAX));
            }
        }
        4 => {
            let c = t.target as usize;
            if !keep_class[c] && (!script_level || !excisable[c]) {
                out.0.push(u32::try_from(c).unwrap_or(u32::MAX));
            }
        }
        0 | 6 => {
            push_matches(pool, names, None, None, keep_class, t.target, &mut out.0);
        }
        _ => {}
    }
}

/// Deltas from one script's traits (script-level rules).
#[allow(
    clippy::too_many_arguments,
    reason = "one shard step over shared statics + keep snapshot"
)]
pub(super) fn script_deltas(
    abc: &Abc,
    names: &[Option<ClassName>],
    excisable: &[bool],
    keep_class: &[bool],
    keep_method: &[bool],
    s: &crate::model::Script,
) -> Deltas {
    let mut out: Deltas = (Vec::new(), Vec::new());
    for t in &s.traits {
        trait_deltas(
            &abc.pool,
            names,
            excisable,
            true,
            keep_class,
            keep_method,
            t,
            &mut out,
        );
    }
    out
}

/// Deltas rooted at kept class `c`: init methods, traits,
/// super/interface name matches.
#[allow(
    clippy::too_many_arguments,
    reason = "one shard step over shared statics + keep snapshot"
)]
pub(super) fn class_deltas(
    abc: &Abc,
    names: &[Option<ClassName>],
    excisable: &[bool],
    keep_class: &[bool],
    keep_method: &[bool],
    c: usize,
) -> Deltas {
    let mut out: Deltas = (Vec::new(), Vec::new());
    if !keep_class[c] {
        return out;
    }
    let inst = &abc.instances[c];
    for m in [inst.init_method, abc.classes[c].init_method] {
        if !keep_method[m.get()] {
            out.1.push(m.raw());
        }
    }
    for t in inst.traits.iter().chain(&abc.classes[c].traits) {
        trait_deltas(
            &abc.pool,
            names,
            excisable,
            false,
            keep_class,
            keep_method,
            t,
            &mut out,
        );
    }
    for r in std::iter::once(inst.super_name).chain(inst.interfaces.iter().copied()) {
        push_matches(
            &abc.pool,
            names,
            None,
            None,
            keep_class,
            r.raw(),
            &mut out.0,
        );
    }
    out
}

/// Deltas rooted at kept method `m`: signature matches, body
/// newclass/newfunction/callstatic/multiname edges (within
/// this class's own definition window excluded, statically),
/// exception types, body traits.
#[allow(
    clippy::too_many_arguments,
    reason = "one shard step over shared statics + keep snapshot + body table"
)]
pub(super) fn method_deltas(
    abc: &Abc,
    irs: &[IrMethod],
    names: &[Option<ClassName>],
    sites: &[Option<DefinitionSite>],
    excisable: &[bool],
    body_of: &[Option<usize>],
    keep_class: &[bool],
    keep_method: &[bool],
    m: usize,
) -> Deltas {
    let mut out: Deltas = (Vec::new(), Vec::new());
    if !keep_method[m] {
        return out;
    }
    let nclass = abc.classes.len();
    let meth = &abc.methods[m];
    for r in std::iter::once(meth.return_type).chain(meth.params.iter().copied()) {
        push_matches(
            &abc.pool,
            names,
            None,
            None,
            keep_class,
            r.raw(),
            &mut out.0,
        );
    }
    let Some(bi) = body_of[m] else {
        return out;
    };
    let ir = &irs[bi];
    for (ii, ins) in ir.instrs.iter().enumerate() {
        match ins.op {
            OP_NEWCLASS => {
                let c = ins.a() as usize;
                let own_definition = sites
                    .get(c)
                    .copied()
                    .flatten()
                    .is_some_and(|site| site.body == bi && ii >= site.start && ii <= site.end);
                if c < nclass && !own_definition && !keep_class[c] {
                    out.0.push(u32::try_from(c).unwrap_or(u32::MAX));
                }
            }
            OP_NEWFUNCTION | OP_CALLSTATIC => {
                let t = ins.a() as usize;
                if t < keep_method.len() && !keep_method[t] {
                    out.1.push(u32::try_from(t).unwrap_or(u32::MAX));
                }
            }
            _ => {}
        }
        if spec(ins.op).is_some_and(|sp| sp.pool == Some(PoolKind::Multiname)) {
            push_matches(
                &abc.pool,
                names,
                Some(sites),
                Some((bi, ii)),
                keep_class,
                ins.a(),
                &mut out.0,
            );
        }
    }
    for e in &abc.bodies[bi].exceptions {
        push_matches(
            &abc.pool,
            names,
            None,
            None,
            keep_class,
            e.type_name.raw(),
            &mut out.0,
        );
    }
    for t in &abc.bodies[bi].traits {
        trait_deltas(
            &abc.pool,
            names,
            excisable,
            false,
            keep_class,
            keep_method,
            t,
            &mut out,
        );
    }
    out
}
