// SPDX-License-Identifier: LGPL-3.0-or-later
//! Post-merge fixups: script-init remaps and class reorganization.
use crate::axis::{ClassIx, Remap};
use crate::cast;
use crate::codec::{decode, encode_model, remap_ops};
use crate::delete::Valve;
use abc::operands::PoolDomain as Pool;
use std::collections::{HashMap, HashSet};
use swf::avm2::types::{AbcFile, Class, Index, Instance, Trait, TraitKind};

/// Reorganize classes per `classesRemap` (FFDec `reorganizeClasses`):
/// backup, permute into place, remap every class reference through the
/// partial map (unmapped refs stay). Code operands go through the
/// per-operand setOperand path (with fixups); trait refs are assigned
/// directly (fixed-width context, no code impact).
pub fn reorganize_classes(app: &mut AbcFile, remap: &Remap<'_>) -> Result<(), Valve> {
    let pairs = remap.class_pairs();
    if pairs.is_empty() {
        return Ok(());
    }
    // Backup + permute.
    let mut backup_inst: HashMap<ClassIx, Instance> = HashMap::new();
    let mut backup_cls: HashMap<ClassIx, Class> = HashMap::new();
    for (from, _) in &pairs {
        backup_inst.insert(
            *from,
            app.instances
                .get(usize::try_from(u32::from(*from)).unwrap_or(usize::MAX))
                .ok_or(Valve::BadClassIndex {
                    index: u32::from(*from),
                })?
                .clone(),
        );
        backup_cls.insert(
            *from,
            app.classes
                .get(usize::try_from(u32::from(*from)).unwrap_or(usize::MAX))
                .ok_or(Valve::BadClassIndex {
                    index: u32::from(*from),
                })?
                .clone(),
        );
    }
    for (from, to) in &pairs {
        let ti = usize::try_from(u32::from(*to)).unwrap_or(usize::MAX);
        app.instances[ti] = backup_inst[from].clone();
        app.classes[ti] = backup_cls[from].clone();
    }
    remap_code_operands(app, remap);
    remap_traits(app, remap)?;
    Ok(())
}

/// Remap class refs in method-body code through the partial map
/// (unmapped refs stay), per-operand setOperand path with fixups.
pub(crate) fn remap_code_operands(app: &mut AbcFile, remap: &Remap<'_>) {
    let minor = app.minor_version;
    // Code operands (in body order, instruction order, operand order).
    for body in &mut app.method_bodies {
        let mut model = decode(&body.code, minor);
        let mut exceptions = body.exceptions.clone();
        let dirty = remap_ops(&mut model, &mut exceptions, |_op, pool, value| {
            if pool != Pool::Class {
                return None;
            }
            let new = u32::from(remap.apply_class(ClassIx::from(value))?);
            if new == value {
                None
            } else {
                Some(new)
            }
        });
        if dirty {
            body.code = encode_model(&model);
            body.exceptions = exceptions;
        }
    }
}

/// Remap class refs in traits (assigned directly — fixed-width context,
/// no code impact): scripts + bodies, then instances + classes via an
/// iterative worklist (every table visited, nested classes expanded like
/// the delete-side worklist).
pub(crate) fn remap_traits(app: &mut AbcFile, remap: &Remap<'_>) -> Result<(), Valve> {
    // Script + body trait refs.
    for s in &mut app.scripts {
        fix_traits(&mut s.traits, remap);
    }
    for b in &mut app.method_bodies {
        fix_traits(&mut b.traits, remap);
    }
    // Instance + class trait refs (iterative worklist; every table visited,
    // nested classes expanded like the delete-side worklist).
    let mut queue: Vec<(bool, usize)> = (0..app.instances.len())
        .map(|i| (true, i))
        .chain((0..app.classes.len()).map(|i| (false, i)))
        .collect();
    let mut visited: HashSet<(bool, usize)> = HashSet::new();
    while let Some((is_inst, idx)) = queue.pop() {
        if !visited.insert((is_inst, idx)) {
            continue;
        }
        let nested: Vec<usize> = {
            let traits = if is_inst {
                &mut app
                    .instances
                    .get_mut(idx)
                    .ok_or(Valve::BadClassIndex {
                        index: cast::to_u32(idx),
                    })?
                    .traits
            } else {
                &mut app
                    .classes
                    .get_mut(idx)
                    .ok_or(Valve::BadClassIndex {
                        index: cast::to_u32(idx),
                    })?
                    .traits
            };
            let mut nested = Vec::new();
            for t in traits.iter_mut() {
                if let TraitKind::Class { class, .. } = &mut t.kind {
                    if let Some(new) = remap.apply_class(ClassIx::from(class.as_u30())) {
                        *class = Index::new(u32::from(new));
                    }
                    nested.push(class.as_u30() as usize);
                }
            }
            nested
        };
        for n in nested {
            queue.push((true, n));
            queue.push((false, n));
        }
    }
    Ok(())
}

/// Remap one trait vector's `TraitClass` refs through the class [`Remap`].
fn fix_traits(traits: &mut [Trait], remap: &Remap<'_>) {
    for t in traits.iter_mut() {
        if let TraitKind::Class { class, .. } = &mut t.kind {
            if let Some(new) = remap.apply_class(ClassIx::from(class.as_u30())) {
                *class = Index::new(u32::from(new));
            }
        }
    }
}
