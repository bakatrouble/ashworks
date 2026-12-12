// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait-table remapping and dangling-reference checks.
use super::keys::trait_method;
use super::Valve;
use crate::axis::{ClassIx, Remap};
use crate::cast;
use crate::walk;
use abc::operands::PoolDomain as Pool;
use std::collections::{HashSet, VecDeque};
use swf::avm2::types::{AbcFile, Index, Trait, TraitKind};

/// A trait-vector location for the iterative class-remap worklist.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Loc {
    Script(usize),
    Body(usize),
    Instance(usize),
    Class(usize),
}

fn traits_at(abc: &mut AbcFile, loc: Loc) -> Option<&mut Vec<Trait>> {
    Some(match loc {
        Loc::Script(i) => &mut abc.scripts.get_mut(i)?.traits,
        Loc::Body(i) => &mut abc.method_bodies.get_mut(i)?.traits,
        Loc::Instance(i) => &mut abc.instances.get_mut(i)?.traits,
        Loc::Class(i) => &mut abc.classes.get_mut(i)?.traits,
    })
}

/// Apply the class-index map to every `TraitClass` ref in every trait
/// vector (scripts, bodies, instances, classes), expanding into nested
/// instance/static traits like FFDec's `removeClassFromTraits` recursion
/// (iterative here; `visited` guards pathological cycles FFDec would
/// recurse into forever).
pub(crate) fn remap_all_traits(abc: &mut AbcFile, remap: &Remap<'_>) -> Result<(), Valve> {
    let mut queue: VecDeque<Loc> = (0..abc.scripts.len())
        .map(Loc::Script)
        .chain((0..abc.method_bodies.len()).map(Loc::Body))
        .chain((0..abc.instances.len()).map(Loc::Instance))
        .chain((0..abc.classes.len()).map(Loc::Class))
        .collect();
    let mut visited: HashSet<Loc> = HashSet::new();
    // Table lengths never change during remap (contents only), so hoist
    // them: keeps the per-vector mutable borrows disjoint and total.
    let n_instances = abc.instances.len();
    let n_classes = abc.classes.len();
    while let Some(loc) = queue.pop_front() {
        if !visited.insert(loc) {
            continue;
        }
        // Steal the class indices first (short borrow), then recurse.
        let nested: Vec<usize> = {
            let traits = traits_at(abc, loc).ok_or(Valve::BadClassIndex { index: u32::MAX })?;
            let mut nested = Vec::new();
            for t in traits.iter_mut() {
                if let TraitKind::Class { class, .. } = &mut t.kind {
                    let old = class.as_u30();
                    let ci = old as usize;
                    if ci >= n_instances || ci >= n_classes {
                        return Err(Valve::BadClassIndex { index: old });
                    }
                    let next = remap
                        .apply_class(ClassIx::from(old))
                        .map_or(old, Into::into);
                    *class = Index::new(next);
                    nested.push(ci);
                }
            }
            nested
        };
        // NOTE: nested classes are queued by their PRE-map identity. Every
        // surviving class is also visited via the initial full-table
        // worklist above, so no definitions are missed — this expansion
        // purely mirrors FFDec's recursion order.
        for ci in nested {
            queue.push_back(Loc::Instance(ci));
            queue.push_back(Loc::Class(ci));
        }
    }
    Ok(())
}

/// Read-only worklist twin: every `TraitClass` ref in every trait vector.
pub(crate) fn all_trait_class_refs(abc: &AbcFile) -> Vec<u32> {
    let mut out = Vec::new();
    let mut grab = |traits: &[Trait]| {
        for t in traits {
            if let TraitKind::Class { class, .. } = &t.kind {
                out.push(class.as_u30());
            }
        }
    };
    for s in &abc.scripts {
        grab(&s.traits);
    }
    for b in &abc.method_bodies {
        grab(&b.traits);
    }
    for i in &abc.instances {
        grab(&i.traits);
    }
    for c in &abc.classes {
        grab(&c.traits);
    }
    out
}

/// Class-axis trait post-check: every `TraitClass` ref that was in bounds
/// before must still be in bounds (pre-existing garbage is skipped — see
/// the body-code check in `delete_scripts_inner`).
pub(crate) fn check_trait_class_refs(app: &AbcFile, orig_len: u32) -> Result<(), Valve> {
    let new_len = cast::to_u32(app.classes.len());
    for v in all_trait_class_refs(app) {
        if v >= orig_len {
            continue;
        }
        if v >= new_len {
            return Err(Valve::DanglingClassRef { value: v });
        }
    }
    Ok(())
}

/// Method-axis post-check: every method reference that was in bounds
/// before must still be in bounds. Pre-existing out-of-range refs (dead
/// code the player tolerates — proven by the class-axis `newclass
/// 1179647` in the wild) are skipped, not flagged.
pub(crate) fn check_method_refs(app: &AbcFile, orig_len: u32) -> Result<(), Valve> {
    let nm = cast::to_u32(app.methods.len());
    // A ref is our damage only if it was valid before and dangles now.
    let bad = |v: u32| v < orig_len && v >= nm;
    for body in &app.method_bodies {
        if bad(body.method.as_u30()) {
            return Err(Valve::DanglingMethodRef {
                value: body.method.as_u30(),
            });
        }
        let refs = walk::scan_operands(&body.code, app.minor_version);
        for r in refs {
            if r.pool == Pool::Method && bad(r.value) {
                return Err(Valve::DanglingMethodRef { value: r.value });
            }
        }
        for t in &body.traits {
            if let Some(m) = trait_method(t) {
                if bad(m) {
                    return Err(Valve::DanglingMethodRef { value: m });
                }
            }
        }
    }
    for s in &app.scripts {
        if bad(s.init_method.as_u30()) {
            return Err(Valve::DanglingMethodRef {
                value: s.init_method.as_u30(),
            });
        }
        for t in &s.traits {
            if let Some(m) = trait_method(t) {
                if bad(m) {
                    return Err(Valve::DanglingMethodRef { value: m });
                }
            }
        }
    }
    for inst in &app.instances {
        if bad(inst.init_method.as_u30()) {
            return Err(Valve::DanglingMethodRef {
                value: inst.init_method.as_u30(),
            });
        }
        for t in &inst.traits {
            if let Some(m) = trait_method(t) {
                if bad(m) {
                    return Err(Valve::DanglingMethodRef { value: m });
                }
            }
        }
    }
    for cls in &app.classes {
        if bad(cls.init_method.as_u30()) {
            return Err(Valve::DanglingMethodRef {
                value: cls.init_method.as_u30(),
            });
        }
        for t in &cls.traits {
            if let Some(m) = trait_method(t) {
                if bad(m) {
                    return Err(Valve::DanglingMethodRef { value: m });
                }
            }
        }
    }
    Ok(())
}
