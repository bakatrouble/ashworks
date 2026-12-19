//! Stage 5 tree-shaking pass application: excise proven class
//! definitions from script inits, drop the classes and their
//! exclusively-referenced methods, remap every index reference,
//! and hand back a self-consistent `(Abc, Vec<IrMethod>)` pair.
//! Any inconsistency is a bounded error; the caller
//! (`super::file`) falls back whole-file to unchanged bytes.
//!
//! Invariants: scripts and their init methods are never removed
//! (script initialization always runs); the constant pool is
//! untouched (pool cleanup is a separate concern); exception
//! entries are never dropped (the rewrite engine remaps ranges),
//! so `newcatch` indices stay valid.

use std::collections::HashMap;

use crate::constant_pool::ConstantPool;
use crate::model::{Abc, Trait};
use crate::op::{OP_CALLSTATIC, OP_NEWCLASS, OP_NEWFUNCTION};

use super::ir::{IrError, IrMethod};
use super::reach::TreeShakePlan;
use super::rewrite::{Removal, remove_instructions};

/// Result of applying a plan: the rewritten file model and its
/// IR bodies (aligned, kept bodies/methods only).
pub struct AppliedShake {
    pub abc: Abc,
    pub irs: Vec<IrMethod>,
    pub classes_removed: u32,
    pub methods_removed: u32,
}

fn remap_trait(
    t: &mut Trait,
    class_map: &[Option<u32>],
    method_map: &[Option<u32>],
) -> Result<(), IrError> {
    let old = t.target;
    match t.wire_tag() {
        1..=3 | 5 => apply_map(method_map, old, &mut t.target),
        4 => apply_map(class_map, old, &mut t.target),
        _ => Ok(()),
    }
}

fn remap_map(map: &[Option<u32>], old: u32) -> Result<u32, IrError> {
    match map.get(old as usize) {
        Some(&Some(new)) => Ok(new),
        _ => Err(IrError::File(format!(
            "tree-shaking: reference to removed index {old} survives"
        ))),
    }
}

fn apply_map(map: &[Option<u32>], old: u32, slot: &mut u32) -> Result<(), IrError> {
    match map.get(old as usize) {
        Some(&Some(new)) => {
            *slot = new;
            Ok(())
        }
        _ => Err(IrError::File(format!(
            "tree-shaking: reference to removed index {old} survives"
        ))),
    }
}

/// Excise definition dances (combined masks per body; the
/// analysis proved windows disjoint, the engine revalidates).
fn excise_dances(
    pool: &ConstantPool,
    irs: &[IrMethod],
    plan: &TreeShakePlan,
) -> Result<Vec<IrMethod>, IrError> {
    // 1. Excise definition dances (combined masks per body; the
    //    analysis proved windows disjoint, the engine revalidates).
    let mut new_irs: Vec<IrMethod> = irs.to_vec();
    let mut masks: HashMap<usize, Vec<bool>> = HashMap::new();
    for site in &plan.sites {
        let Some(src) = irs.get(site.body) else {
            return Err(IrError::File(
                "tree-shaking: excision body out of range".to_string(),
            ));
        };
        let mask = masks
            .entry(site.body)
            .or_insert_with(|| vec![false; src.instrs.len()]);
        for slot in &mut mask[site.start..=site.end] {
            *slot = true;
        }
    }
    for (body, mask) in &masks {
        let Some(target) = new_irs.get(*body) else {
            return Err(IrError::File(
                "tree-shaking: excision body out of range".to_string(),
            ));
        };
        match remove_instructions(pool, target, mask)? {
            Removal::Removed(ir, _) => new_irs[*body] = ir,
            Removal::Skipped(reason) => {
                return Err(IrError::File(format!(
                    "tree-shaking: script excision skipped ({reason})"
                )));
            }
        }
    }
    Ok(new_irs)
}

fn build_map(len: usize, removed: &std::collections::HashSet<u32>) -> Vec<Option<u32>> {
    let mut map: Vec<Option<u32>> = Vec::with_capacity(len);
    let mut next: u32 = 0;
    for old in 0..len {
        let old32 = u32::try_from(old).unwrap_or(u32::MAX);
        if removed.contains(&old32) {
            map.push(None);
        } else {
            map.push(Some(next));
            next = next.saturating_add(1);
        }
    }
    map
}
/// Rewrite body operands + method fields in kept IRs.
/// Bodies of removed methods are dropped by the caller;
/// their (now dangling) operands are never rewritten.
fn rewrite_operands(
    new_irs: &mut [IrMethod],
    removed_method: &std::collections::HashSet<u32>,
    class_map: &[Option<u32>],
    method_map: &[Option<u32>],
) -> Result<(), IrError> {
    // 3. Rewrite body operands + method fields in kept IRs.
    //    Bodies of removed methods are dropped below; their (now
    //    dangling) operands are never rewritten or emitted.
    for ir in new_irs.iter_mut() {
        if removed_method.contains(&ir.method) {
            continue;
        }
        apply_map(method_map, ir.method, &mut ir.method)?;
        for ins in &mut ir.instrs {
            match ins.op {
                OP_NEWCLASS => {
                    let first = ins.operands.first_mut().ok_or_else(|| {
                        IrError::File("tree-shaking: newclass operand missing".to_string())
                    })?;
                    apply_map(class_map, *first, first)?;
                }
                OP_NEWFUNCTION | OP_CALLSTATIC => {
                    let first = ins.operands.first_mut().ok_or_else(|| {
                        IrError::File("tree-shaking: method operand missing".to_string())
                    })?;
                    apply_map(method_map, *first, first)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Apply `plan` (from [`super::reach::analyze`]) to `(abc, irs)`.
/// `irs` must align with `abc.bodies` (the `decode_abc_ir` pair).
pub fn apply(abc: &Abc, irs: &[IrMethod], plan: &TreeShakePlan) -> Result<AppliedShake, IrError> {
    let pool: &ConstantPool = &abc.pool;
    let mut new_irs = excise_dances(pool, irs, plan)?;
    // 2. Index remaps (old -> new position, removed -> None).
    let removed_class: std::collections::HashSet<u32> =
        plan.remove_classes.iter().copied().collect();
    let removed_method: std::collections::HashSet<u32> =
        plan.remove_methods.iter().copied().collect();
    let class_map = build_map(abc.classes.len(), &removed_class);
    let method_map = build_map(abc.methods.len(), &removed_method);
    rewrite_operands(&mut new_irs, &removed_method, &class_map, &method_map)?;
    // 4. Structured surgery.
    let mut out = abc.clone();
    // Scripts: drop defining traits of removed classes, remap rest.
    let dropped: std::collections::HashSet<(usize, usize)> =
        plan.sites.iter().map(|s| (s.script, s.trait_pos)).collect();
    for (si, s) in out.scripts.iter_mut().enumerate() {
        s.init_method = crate::model::MethodIdx(remap_map(&method_map, s.init_method.raw())?);
        let mut kept: Vec<Trait> = Vec::with_capacity(s.traits.len());
        for (ti, mut t) in std::mem::take(&mut s.traits).into_iter().enumerate() {
            if dropped.contains(&(si, ti)) {
                continue;
            }
            remap_trait(&mut t, &class_map, &method_map)?;
            kept.push(t);
        }
        s.traits = kept;
    }
    // Instances/classes: retain kept pairs, remap fields/traits.
    let mut instances = Vec::with_capacity(out.instances.len());
    let mut classes = Vec::with_capacity(out.classes.len());
    for (c, (inst, cls)) in out
        .instances
        .into_iter()
        .zip(out.classes.clone())
        .enumerate()
    {
        let old = u32::try_from(c).unwrap_or(u32::MAX);
        if removed_class.contains(&old) {
            continue;
        }
        let mut inst = inst;
        inst.init_method = crate::model::MethodIdx(remap_map(&method_map, inst.init_method.raw())?);
        for t in &mut inst.traits {
            remap_trait(t, &class_map, &method_map)?;
        }
        let mut cls = cls;
        cls.init_method = crate::model::MethodIdx(remap_map(&method_map, cls.init_method.raw())?);
        for t in &mut cls.traits {
            remap_trait(t, &class_map, &method_map)?;
        }
        instances.push(inst);
        classes.push(cls);
    }
    out.instances = instances;
    out.classes = classes;
    out.methods = out
        .methods
        .into_iter()
        .enumerate()
        .filter(|(m, _)| !removed_method.contains(&u32::try_from(*m).unwrap_or(u32::MAX)))
        .map(|(_, m)| m)
        .collect();
    // Bodies: retain kept-method bodies (in order), remap fields.
    let mut bodies = Vec::with_capacity(out.bodies.len());
    for mut b in out.bodies {
        if removed_method.contains(&b.method.raw()) {
            continue;
        }
        b.method = crate::model::MethodIdx(remap_map(&method_map, b.method.raw())?);
        for t in &mut b.traits {
            remap_trait(t, &class_map, &method_map)?;
        }
        bodies.push(b);
    }
    out.bodies = bodies;
    // IRs: same retention/order as structured bodies (original
    // pairing decides retention; operands were remapped above).
    let retained: Vec<IrMethod> = irs
        .iter()
        .zip(new_irs)
        .filter(|(orig, _)| !removed_method.contains(&orig.method))
        .map(|(_, ir)| ir)
        .collect();
    if retained.len() != out.bodies.len() {
        return Err(IrError::File(
            "tree-shaking: body count mismatch after surgery".to_string(),
        ));
    }
    Ok(AppliedShake {
        classes_removed: u32::try_from(plan.remove_classes.len()).unwrap_or(u32::MAX),
        methods_removed: u32::try_from(plan.remove_methods.len()).unwrap_or(u32::MAX),
        abc: out,
        irs: retained,
    })
}
