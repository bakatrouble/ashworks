//! Pool-cleanup live-site enumeration and the decision ([`analyze`]).

use std::collections::VecDeque;

use crate::constant_pool::{
    C_DECIMAL, C_DOUBLE, C_EXPLICIT_NS, C_INTEGER, C_MULTINAME, C_MULTINAME_A, C_NAMESPACE,
    C_NS_SET, C_PACKAGE_INTERNAL_NS, C_PACKAGE_NS, C_PRIVATE_NS, C_PROTECTED_NS, C_QNAME,
    C_QNAME_A, C_STATIC_PROTECTED_NS, C_TYPE_NAME, C_UINTEGER, C_UTF8, ConstantPool,
    MINOR_WITH_DECIMAL, Multiname,
};
use crate::model::{Abc, Trait};
use crate::op::OP_CONVERT_M_P;
use crate::operands::{PoolDomain, operands_for};
use crate::verify::tables::{Form, PoolKind, spec};

use super::analysis::validate;
use super::ir::{IrInstr, IrMethod};
use super::pool::{
    Family, PoolDecision, PoolMaps, PoolPlan, SKIP_BODY_TABLE, SKIP_BOUNDS, SKIP_DECIMAL_OPCODE,
    SKIP_DEFAULT_KIND, SKIP_INCONSISTENT, SKIP_INVALID_IR, SKIP_NAMESPACE_KIND, SKIP_SHAPE,
    SKIP_UNKNOWN_OPCODE, pool_len,
};

const NS_KINDS: [u8; 7] = [
    C_PRIVATE_NS,
    C_NAMESPACE,
    C_PACKAGE_NS,
    C_PACKAGE_INTERNAL_NS,
    C_PROTECTED_NS,
    C_EXPLICIT_NS,
    C_STATIC_PROTECTED_NS,
];

const METHOD_HAS_OPTIONAL: u8 = 0x08;
const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
const CLASS_FLAG_PROTECTED: u8 = 0x08;

struct LiveSets {
    live: [Vec<bool>; 8],
    queues: [VecDeque<u32>; 8],
    lens: [usize; 8],
}

impl LiveSets {
    fn new(pool: &ConstantPool) -> Self {
        let mut lens = [0usize; 8];
        for family in Family::ALL {
            lens[family.idx()] = pool_len(pool, family);
        }
        Self {
            live: std::array::from_fn(|i| vec![false; lens[i]]),
            queues: std::array::from_fn(|_| VecDeque::new()),
            lens,
        }
    }

    fn mark(&mut self, family: Family, index: u32) -> Result<(), &'static str> {
        if index == 0 {
            return Ok(());
        }
        let slot = index as usize;
        if slot >= self.lens[family.idx()] {
            return Err(SKIP_BOUNDS);
        }
        if !self.live[family.idx()][slot] {
            self.live[family.idx()][slot] = true;
            self.queues[family.idx()].push_back(index);
        }
        Ok(())
    }
}

/// Pool family of a default `(value, kind)` pair (mirrors the merge
/// encoder's kind switch; passthrough kinds with a nonzero value skip).
pub(crate) fn default_value_family(value: u32, kind: u8) -> Result<Option<Family>, &'static str> {
    if value == 0 {
        return Ok(None);
    }
    Ok(Some(match kind {
        C_UTF8 => Family::Str,
        C_INTEGER => Family::Int,
        C_UINTEGER => Family::Uint,
        C_DOUBLE => Family::Double,
        C_DECIMAL => Family::Decimal,
        C_PRIVATE_NS
        | C_NAMESPACE
        | C_PACKAGE_NS
        | C_PACKAGE_INTERNAL_NS
        | C_PROTECTED_NS
        | C_EXPLICIT_NS
        | C_STATIC_PROTECTED_NS => Family::Ns,
        C_QNAME | C_QNAME_A | C_MULTINAME | C_MULTINAME_A | C_TYPE_NAME => Family::Mn,
        C_NS_SET => Family::NsSet,
        _ => return Err(SKIP_DEFAULT_KIND),
    }))
}

fn mark_default(live: &mut LiveSets, value: u32, kind: u8) -> Result<(), &'static str> {
    if let Some(family) = default_value_family(value, kind)? {
        live.mark(family, value)?;
    }
    Ok(())
}

fn mark_trait(live: &mut LiveSets, t: &Trait) -> Result<(), &'static str> {
    live.mark(Family::Mn, t.name.raw())?;
    match t.wire_tag() {
        0 | 6 => {
            live.mark(Family::Mn, t.target)?;
            mark_default(live, t.value.index, t.value.kind)
        }
        1..=5 => {
            if t.value.index != 0 {
                Err(SKIP_INCONSISTENT)
            } else {
                Ok(())
            }
        }
        _ => Err(SKIP_INCONSISTENT),
    }
}

/// Pool family of an instruction operand: the verifier table and
/// `crate::operands` must agree (same family, or both non-pool).
pub(crate) fn body_pool_family(ins: &IrInstr, minor: u16) -> Result<Option<Family>, &'static str> {
    let sp = spec(ins.op).ok_or(SKIP_UNKNOWN_OPCODE)?;
    if ins.op == OP_CONVERT_M_P && minor < MINOR_WITH_DECIMAL {
        return Err(SKIP_SHAPE);
    }
    if sp.pool == Some(PoolKind::Decimal) {
        return Err(SKIP_DECIMAL_OPCODE);
    }
    let defs = operands_for(minor, ins.op);
    let domain_family = |domain: PoolDomain| -> Result<Option<Family>, &'static str> {
        Ok(match domain {
            PoolDomain::Raw
            | PoolDomain::NamespaceSet
            | PoolDomain::Method
            | PoolDomain::Class
            | PoolDomain::Metadata => {
                if domain == PoolDomain::NamespaceSet {
                    return Err(SKIP_SHAPE);
                }
                None
            }
            PoolDomain::String => Some(Family::Str),
            PoolDomain::Int => Some(Family::Int),
            PoolDomain::UInt => Some(Family::Uint),
            PoolDomain::Double => Some(Family::Double),
            PoolDomain::Multiname => Some(Family::Mn),
            PoolDomain::Namespace => Some(Family::Ns),
            PoolDomain::Unsupported => return Err(SKIP_SHAPE),
        })
    };
    if sp.form == Form::Debug {
        let ok = defs.len() == 4
            && domain_family(defs[1].domain)? == Some(Family::Str)
            && domain_family(defs[0].domain)?.is_none()
            && domain_family(defs[2].domain)?.is_none()
            && domain_family(defs[3].domain)?.is_none();
        return if ok {
            Ok(Some(Family::Str))
        } else {
            Err(SKIP_SHAPE)
        };
    }
    if sp.form == Form::None && !defs.is_empty() {
        return Err(SKIP_SHAPE);
    }
    if defs.len() > 2 {
        return Err(SKIP_SHAPE);
    }
    if let Some(second) = defs.get(1)
        && domain_family(second.domain)?.is_some()
    {
        return Err(SKIP_SHAPE);
    }
    let operand_family = match defs.first() {
        Some(def) => domain_family(def.domain)?,
        None => None,
    };
    let verify_family = sp.pool.map(Family::from_pool_kind);
    match (verify_family, operand_family) {
        (Some(f), Some(g)) if f == g => Ok(verify_family),
        (None, None) => Ok(None),
        _ => Err(SKIP_SHAPE),
    }
}

fn mark_bodies(abc: &Abc, irs: &[IrMethod], live: &mut LiveSets) -> Result<(), &'static str> {
    for (body, ir) in abc.bodies.iter().zip(irs) {
        let mut families: Vec<Option<Family>> = Vec::with_capacity(ir.instrs.len());
        for ins in &ir.instrs {
            families.push(body_pool_family(ins, abc.minor)?);
        }
        if validate(ir).is_err() {
            return Err(SKIP_INVALID_IR);
        }
        for (ins, family) in ir.instrs.iter().zip(&families) {
            let Some(family) = family else { continue };
            if *family == Family::Str && spec(ins.op).is_some_and(|sp| sp.form == Form::Debug) {
                let name = ins.debug.map(|d| d.name).ok_or(SKIP_INVALID_IR)?;
                live.mark(Family::Str, name)?;
            } else {
                live.mark(*family, ins.a())?;
            }
        }
        for e in &body.exceptions {
            live.mark(Family::Mn, e.type_name.raw())?;
            live.mark(Family::Mn, e.variable_name.raw())?;
        }
        for t in &body.traits {
            mark_trait(live, t)?;
        }
    }
    Ok(())
}

fn mark_methods_metadata(abc: &Abc, live: &mut LiveSets) -> Result<(), &'static str> {
    for m in &abc.methods {
        let has_optional = m.flags & METHOD_HAS_OPTIONAL != 0;
        let has_param_names = m.flags & METHOD_HAS_PARAM_NAMES != 0;
        if (!has_optional && !m.optional.is_empty())
            || (has_optional && m.optional.len() > m.params.len())
            || (!has_param_names && !m.param_names.is_empty())
            || (has_param_names && m.param_names.len() != m.params.len())
        {
            return Err(SKIP_INCONSISTENT);
        }
        live.mark(Family::Mn, m.return_type.raw())?;
        for &p in &m.params {
            live.mark(Family::Mn, p.raw())?;
        }
        live.mark(Family::Str, m.name.raw())?;
        for v in &m.optional {
            mark_default(live, v.index, v.kind)?;
        }
        for &name in &m.param_names {
            live.mark(Family::Str, name.raw())?;
        }
    }
    for md in &abc.metadata {
        live.mark(Family::Str, md.name.raw())?;
        for &k in &md.keys {
            live.mark(Family::Str, k.raw())?;
        }
        for &v in &md.values {
            live.mark(Family::Str, v.raw())?;
        }
    }
    Ok(())
}

fn mark_unified(abc: &Abc, live: &mut LiveSets) -> Result<(), &'static str> {
    mark_methods_metadata(abc, live)?;
    for inst in &abc.instances {
        if (inst.flags & CLASS_FLAG_PROTECTED != 0) != inst.has_protected_ns
            || (!inst.has_protected_ns && inst.protected_ns != 0)
        {
            return Err(SKIP_INCONSISTENT);
        }
        live.mark(Family::Mn, inst.name.raw())?;
        live.mark(Family::Mn, inst.super_name.raw())?;
        if inst.has_protected_ns {
            live.mark(Family::Ns, inst.protected_ns.raw())?;
        }
        for &iface in &inst.interfaces {
            live.mark(Family::Mn, iface.raw())?;
        }
        for t in &inst.traits {
            mark_trait(live, t)?;
        }
    }
    for cls in &abc.classes {
        for t in &cls.traits {
            mark_trait(live, t)?;
        }
    }
    for script in &abc.scripts {
        for t in &script.traits {
            mark_trait(live, t)?;
        }
    }
    for body in &abc.bodies {
        if abc.minor == 15 && body.exceptions.iter().any(|e| e.variable_name != 0) {
            return Err(SKIP_INCONSISTENT);
        }
    }
    Ok(())
}

fn close_over_pool(pool: &ConstantPool, live: &mut LiveSets) -> Result<(), &'static str> {
    loop {
        let mut progressed = false;
        for family in Family::ALL {
            while let Some(index) = live.queues[family.idx()].pop_front() {
                let at = index as usize;
                progressed = true;
                match family {
                    Family::Ns => {
                        let (kind, name) = pool.namespaces[at];
                        if !NS_KINDS.contains(&kind) {
                            return Err(SKIP_NAMESPACE_KIND);
                        }
                        live.mark(Family::Str, name)?;
                    }
                    Family::NsSet => {
                        for &ns in &pool.ns_sets[at].clone() {
                            live.mark(Family::Ns, ns)?;
                        }
                    }
                    Family::Mn => match &pool.multinames[at] {
                        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
                            live.mark(Family::Ns, *ns)?;
                            live.mark(Family::Str, *name)?;
                        }
                        Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
                            live.mark(Family::Str, *name)?;
                        }
                        Multiname::RTQNameL | Multiname::RTQNameLA => {}
                        Multiname::Multiname { name, ns_set }
                        | Multiname::MultinameA { name, ns_set } => {
                            live.mark(Family::Str, *name)?;
                            live.mark(Family::NsSet, *ns_set)?;
                        }
                        Multiname::MultinameL { ns_set } | Multiname::MultinameLA { ns_set } => {
                            live.mark(Family::NsSet, *ns_set)?;
                        }
                        Multiname::TypeName { name, params } => {
                            let (name, params) = (*name, params.clone());
                            live.mark(Family::Mn, name)?;
                            for p in params {
                                live.mark(Family::Mn, p)?;
                            }
                        }
                    },
                    _ => {}
                }
            }
        }
        if !progressed {
            return Ok(());
        }
    }
}

/// Whole-file pool-cleanup decision (`irs` must align with `abc.bodies`).
#[must_use]
pub fn analyze(abc: &Abc, irs: &[IrMethod]) -> PoolDecision {
    match analyze_checked(abc, irs) {
        Ok(plan) => plan,
        Err(reason) => PoolDecision::Skip(reason),
    }
}

fn analyze_checked(abc: &Abc, irs: &[IrMethod]) -> Result<PoolDecision, &'static str> {
    if irs.len() != abc.bodies.len() || abc.instances.len() != abc.classes.len() {
        return Err(SKIP_BODY_TABLE);
    }
    for (body, ir) in abc.bodies.iter().zip(irs) {
        if ir.method != body.method
            || ir.minor != abc.minor
            || ir.exceptions.len() != body.exceptions.len()
            || ir
                .exceptions
                .iter()
                .zip(&body.exceptions)
                .any(|(a, b)| a.type_name != b.type_name || a.name != b.variable_name)
        {
            return Err(SKIP_BODY_TABLE);
        }
    }
    let mut live = LiveSets::new(&abc.pool);
    mark_unified(abc, &mut live)?;
    mark_bodies(abc, irs, &mut live)?;
    close_over_pool(&abc.pool, &mut live)?;
    let mut maps: [Vec<Option<u32>>; 8] = std::array::from_fn(|i| vec![None; live.lens[i]]);
    let mut removed: u32 = 0;
    for family in Family::ALL {
        let i = family.idx();
        if live.lens[i] == 0 {
            continue;
        }
        let mut next: u32 = 0;
        maps[i][0] = Some(0);
        for (slot, was_live) in maps[i].iter_mut().skip(1).zip(live.live[i].iter().skip(1)) {
            if *was_live {
                next = next.saturating_add(1);
                *slot = Some(next);
            } else {
                removed = removed.saturating_add(1);
            }
        }
    }
    Ok(PoolDecision::Plan(PoolPlan {
        entries_removed: removed,
        maps: PoolMaps { maps },
    }))
}
