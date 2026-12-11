// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-axis compaction and the transplant inner worker.
use super::doom::{collect_doomed_classes, collect_doomed_methods};
use super::keys::trait_method_mut;
use super::traits::{check_method_refs, check_trait_class_refs, remap_all_traits};
use super::{TransplantReport, Valve};
use crate::axis::{ClassIx, MethodIx, Remap};
use crate::cast;
use crate::codec::{decode, encode_model, remap_ops};
use crate::opcodes::Pool;
use crate::walk;
use rayon::prelude::*;
use std::collections::HashSet;
use swf::avm2::types::{AbcFile, Index, Method, Trait};

/// FFDec `removeMethod` loop, single-pass form: drop doomed bodies once,
/// compact every method reference via the shift [`Remap`] (net of FFDec's
/// ascending delete loop; garbage operands pass through unchanged).
fn remove_methods(app: &mut AbcFile, doomed: &[usize]) {
    if doomed.is_empty() {
        return;
    }
    let minor = app.minor_version;
    let remap = Remap::shift(doomed);
    // Drop all doomed bodies at once (original indices).
    app.method_bodies
        .retain(|b| doomed.binary_search(&(b.method.as_u30() as usize)).is_err());
    // One traversal: body owner, code Method operands, body trait refs.
    app.method_bodies.par_iter_mut().for_each(|body| {
        let old = body.method.as_u30();
        let owner = remap
            .apply_method(MethodIx::from(old))
            .map_or(old, Into::into);
        if owner != old {
            body.method = Index::new(owner);
        }
        let mut model = decode(&body.code, minor);
        let mut exc = body.exceptions.clone();
        let dirty = remap_ops(&mut model, &mut exc, |_op, pool, value| {
            if pool != Pool::Method {
                return None;
            }
            let next = remap
                .apply_method(MethodIx::from(value))
                .map_or(value, Into::into);
            if next == value {
                None
            } else {
                Some(next)
            }
        });
        if dirty {
            body.code = encode_model(&model);
            body.exceptions = exc;
        }
        for t in &mut body.traits {
            remap_body_trait(t, &remap);
        }
    });
    for s in &mut app.scripts {
        remap_init(&mut s.init_method, &remap);
        for t in &mut s.traits {
            remap_trait_method(t, &remap);
        }
    }
    for inst in &mut app.instances {
        remap_init(&mut inst.init_method, &remap);
        for t in &mut inst.traits {
            remap_trait_method(t, &remap);
        }
    }
    for cls in &mut app.classes {
        remap_init(&mut cls.init_method, &remap);
        for t in &mut cls.traits {
            remap_trait_method(t, &remap);
        }
    }
    // Rebuild the method table with one filter (original indices).
    let mut kept: Vec<Method> = Vec::with_capacity(app.methods.len());
    for (i, m) in std::mem::take(&mut app.methods).into_iter().enumerate() {
        if doomed.binary_search(&i).is_err() {
            kept.push(m);
        }
    }
    app.methods = kept;
}

/// Remap one body-trait method slot via the method [`Remap`].
fn remap_body_trait(t: &mut Trait, remap: &Remap<'_>) {
    if let Some(mr) = trait_method_mut(&mut t.kind) {
        let old = mr.as_u30();
        let next = remap
            .apply_method(MethodIx::from(old))
            .map_or(old, Into::into);
        if next != old {
            *mr = Index::new(next);
        }
    }
}

/// Remap one init-method slot via the method [`Remap`].
fn remap_init(slot: &mut Index<Method>, remap: &Remap<'_>) {
    let old = slot.as_u30();
    let next = remap
        .apply_method(MethodIx::from(old))
        .map_or(old, Into::into);
    if next != old {
        *slot = Index::new(next);
    }
}

/// Remap one trait's method slot, if any, via the method [`Remap`].
fn remap_trait_method(t: &mut Trait, remap: &Remap<'_>) {
    remap_body_trait(t, remap);
}

/// Inner transplant worker (see `transplant` for the atomic wrapper).
pub fn delete_scripts_inner<S: std::hash::BuildHasher>(
    app: &mut AbcFile,
    scripts_to_delete: &HashSet<usize, S>,
) -> Result<TransplantReport, Valve> {
    // Original table lengths: refs already out of bounds here are
    // pre-existing garbage (dead code the player tolerates — e.g. the
    // wild `newclass 1179647` in the wild); only newly-dangled refs valve.
    let orig_class_len = cast::to_u32(app.classes.len());
    let orig_method_len = cast::to_u32(app.methods.len());
    // Classes owned by the doomed scripts (top-level TraitClass only;
    // nested ownership expanded in collect_doomed_methods).
    let mut doomed_classes: Vec<usize> = collect_doomed_classes(app, scripts_to_delete)?;

    // Methods owned by the doomed scripts/classes (+ closure targets).
    let doomed_methods = collect_doomed_methods(app, scripts_to_delete, &mut doomed_classes)?;

    // 1. Method axis first (FFDec packMethods-before-removeClass order):
    //    drop doomed bodies, compact every method reference.
    remove_methods(app, &doomed_methods);

    // 2. Remap class operands in surviving bodies (FFDec `removeClass`
    //    body-code loop).
    remap_class_operands(app, &doomed_classes);

    // 3. Remap TraitClass refs everywhere (FFDec `removeClassFromTraits`).
    let class_remap = Remap::shift(&doomed_classes);
    remap_all_traits(app, &class_remap)?;

    // 4. Drop the class slots (FFDec `instance_info`/`class_info` removal,
    //    ascending with compensation).
    for (removed, &ci) in doomed_classes.iter().enumerate() {
        app.instances.remove(ci - removed);
        app.classes.remove(ci - removed);
    }

    // 5. Drop the scripts (FFDec `script_info` removal).
    {
        let mut scripts = std::mem::take(&mut app.scripts);
        let mut kept = Vec::with_capacity(scripts.len());
        for (si, s) in scripts.drain(..).enumerate() {
            if !scripts_to_delete.contains(&si) {
                kept.push(s);
            }
        }
        app.scripts = kept;
    }

    // 6. Dangling post-checks on both axes (FFDec would leave `==` refs
    //    dangling; we refuse instead).
    check_dangling_refs(app, orig_class_len, orig_method_len)?;

    Ok(TransplantReport {
        removed_scripts: scripts_to_delete.len(),
        removed_classes: doomed_classes.len(),
        removed_methods: doomed_methods.len(),
    })
}

/// Remap class operands in surviving bodies (FFDec `removeClass`
/// body-code loop; `newclass` is the only live opcode with a class
/// operand — `callinterface` shares the marker but is a dead opcode).
/// Per-operand setOperand parity with fixups. Per-body independent
/// (uniform shift table) → parallel.
fn remap_class_operands(app: &mut AbcFile, doomed_classes: &[usize]) {
    let minor = app.minor_version;
    let remap = Remap::shift(doomed_classes);
    app.method_bodies.par_iter_mut().for_each(|body| {
        let mut model = decode(&body.code, minor);
        let mut exc = body.exceptions.clone();
        let dirty = remap_ops(&mut model, &mut exc, |_op, pool, value| {
            if pool != Pool::Class {
                return None;
            }
            let new = remap
                .apply_class(ClassIx::from(value))
                .map_or(value, Into::into);
            if new == value {
                None
            } else {
                Some(new)
            }
        });
        if dirty {
            body.code = encode_model(&model);
            body.exceptions = exc;
        }
    });
}

/// Dangling post-checks on both axes (FFDec would leave `==` refs
/// dangling; we refuse instead). Bodies scan in parallel; the reported
/// error is still the lowest body index, as before.
fn check_dangling_refs(
    app: &AbcFile,
    orig_class_len: u32,
    orig_method_len: u32,
) -> Result<(), Valve> {
    let minor = app.minor_version;
    let new_len = cast::to_u32(app.classes.len());
    let dangled: Vec<(usize, u32, usize, u32)> = app
        .method_bodies
        .par_iter()
        .enumerate()
        .filter_map(|(bi, body)| {
            let refs = walk::scan_operands(&body.code, minor);
            let mut first: Option<(usize, u32)> = None;
            for r in refs {
                if r.pool != Pool::Class {
                    continue;
                }
                if r.value >= orig_class_len {
                    continue; // pre-existing garbage (dead code the player
                              // tolerates); FFDec ships it too — not our damage.
                }
                if r.value >= new_len && first.is_none_or(|(off, _)| r.offset < off) {
                    first = Some((r.offset, r.value));
                }
            }
            first.map(|(off, val)| (bi, body.method.as_u30(), off, val))
        })
        .collect();
    if let Some((bi, method, off, val)) = dangled.into_iter().min_by_key(|t| t.0) {
        eprintln!(
            "abc-transplant: dangled class ref: body={bi} method={method} off={off} val={val}"
        );
        return Err(Valve::DanglingClassRef { value: val });
    }
    check_trait_class_refs(app, orig_class_len)?;
    check_method_refs(app, orig_method_len)?;
    Ok(())
}
