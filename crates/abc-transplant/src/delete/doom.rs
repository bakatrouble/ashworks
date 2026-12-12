// SPDX-License-Identifier: LGPL-3.0-or-later
//! Doomed-set computation: which methods die with the deleted scripts.
use super::keys::{check_method_idx, trait_method};
use super::Valve;
use crate::cast;
use crate::walk;
use abc::operands::PoolDomain as Pool;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};
use swf::avm2::types::{AbcFile, TraitKind};

/// `newfunction` opcode: its method operand names a closure owned by the
/// enclosing body (FFDec `NewFunctionIns`, `packMethods` GC root).
const OP_NEWFUNCTION: u8 = abc::op::OP_NEWFUNCTION;

/// Compute the full doomed-method set for the transplant and expand
/// `doomed_classes` with nested `TraitClass` ownership (mxmlc never emits
/// those; supported for generality).
///
/// Roots: doomed scripts' init methods + methods named by their traits;
/// doomed classes' iinit/cinit + methods named by their instance/static
/// traits. Closure: `newfunction` targets of doomed bodies (orphan-closure
/// GC à la `packMethods`; unconditional — see module docs).
pub(crate) fn collect_doomed_methods<S: std::hash::BuildHasher>(
    app: &AbcFile,
    doomed_scripts: &HashSet<usize, S>,
    doomed_classes: &mut Vec<usize>,
) -> Result<Vec<usize>, Valve> {
    expand_nested_ownership(app, doomed_classes)?;
    let nm = app.methods.len();
    let mut doomed = doom_roots(app, doomed_scripts, doomed_classes, nm)?;
    doom_closures(app, nm, &mut doomed)?;
    let mut out: Vec<usize> = doomed.into_iter().map(|m| m as usize).collect();
    out.sort_unstable();
    Ok(out)
}

/// Classes owned by the doomed scripts (top-level TraitClass only;
/// nested ownership is expanded later in collect_doomed_methods).
pub(crate) fn collect_doomed_classes<S: std::hash::BuildHasher>(
    app: &AbcFile,
    doomed_scripts: &HashSet<usize, S>,
) -> Result<Vec<usize>, Valve> {
    let mut doomed_classes: Vec<usize> = Vec::new();
    for &si in doomed_scripts {
        let script = app.scripts.get(si).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(si),
        })?;
        for t in &script.traits {
            if let TraitKind::Class { class, .. } = &t.kind {
                let ci = class.as_u30() as usize;
                if ci >= app.instances.len() {
                    return Err(Valve::BadClassIndex {
                        index: cast::to_u32(ci),
                    });
                }
                doomed_classes.push(ci);
            }
        }
    }
    doomed_classes.sort_unstable();
    doomed_classes.dedup();
    Ok(doomed_classes)
}

/// Nested `TraitClass` ownership expansion (mxmlc never emits those;
/// supported for generality).
fn expand_nested_ownership(app: &AbcFile, doomed_classes: &mut Vec<usize>) -> Result<(), Valve> {
    let mut queue: VecDeque<usize> = doomed_classes.iter().copied().collect();
    let mut seen: HashSet<usize> = queue.iter().copied().collect();
    while let Some(ci) = queue.pop_front() {
        let inst = app.instances.get(ci).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(ci),
        })?;
        let cls = app.classes.get(ci).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(ci),
        })?;
        for t in inst.traits.iter().chain(cls.traits.iter()) {
            if let TraitKind::Class { class, .. } = &t.kind {
                let n = class.as_u30() as usize;
                if n >= app.instances.len() {
                    return Err(Valve::BadClassIndex {
                        index: cast::to_u32(n),
                    });
                }
                if seen.insert(n) {
                    doomed_classes.push(n);
                    queue.push_back(n);
                }
            }
        }
    }
    doomed_classes.sort_unstable();
    Ok(())
}

/// Roots: doomed scripts' init methods + methods named by their traits;
/// doomed classes' iinit/cinit + methods named by their traits.
fn doom_roots<S: std::hash::BuildHasher>(
    app: &AbcFile,
    doomed_scripts: &HashSet<usize, S>,
    doomed_classes: &[usize],
    nm: usize,
) -> Result<HashSet<u32>, Valve> {
    let mut doomed: HashSet<u32> = HashSet::new();
    let mut push_method = |v: u32| -> Result<(), Valve> {
        check_method_idx(nm, v)?;
        doomed.insert(v);
        Ok(())
    };
    for &si in doomed_scripts {
        let script = app.scripts.get(si).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(si),
        })?;
        push_method(script.init_method.as_u30())?;
        for t in &script.traits {
            if let Some(m) = trait_method(t) {
                push_method(m)?;
            }
        }
    }
    for &ci in doomed_classes {
        let inst = app.instances.get(ci).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(ci),
        })?;
        let cls = app.classes.get(ci).ok_or(Valve::BadClassIndex {
            index: cast::to_u32(ci),
        })?;
        push_method(inst.init_method.as_u30())?;
        push_method(cls.init_method.as_u30())?;
        for t in inst.traits.iter().chain(cls.traits.iter()) {
            if let Some(m) = trait_method(t) {
                push_method(m)?;
            }
        }
    }
    Ok(doomed)
}

/// `newfunction` closure with FFDec `packMethods` usage counting: a closure
/// target dies only when no surviving method references it. (Unconditional
/// pull-in would delete shared closures FFDec keeps — not byte-exact.)
///
/// Shared scan: every body is walked once, in parallel, for newfunction
/// targets; the naive version re-walked per method (O(M×B)).
fn doom_closures(app: &AbcFile, nm: usize, doomed: &mut HashSet<u32>) -> Result<(), Valve> {
    let minor = app.minor_version;
    let scans: Vec<Result<(u32, Vec<u32>), Valve>> = app
        .method_bodies
        .par_iter()
        .map(|body| {
            let mut targets = Vec::new();
            for r in walk::scan_operands(&body.code, minor) {
                if r.pool == Pool::Method && r.op == OP_NEWFUNCTION {
                    // FFDec: `operands[0] < size` guard; negatives would
                    // crash it on lookup, so fall back for those.
                    if cast::wrap_i32(r.value) < 0 {
                        return Err(Valve::BadMethodIndex { index: r.value });
                    }
                    if (r.value as usize) < nm {
                        targets.push(r.value);
                    }
                }
            }
            Ok((body.method.as_u30(), targets))
        })
        .collect();
    let mut refs_by_method: HashMap<u32, Vec<u32>> = HashMap::new();
    for r in scans {
        let (m, ts) = r?;
        refs_by_method.entry(m).or_default().extend(ts);
    }
    {
        // usage[target] = refs from non-doomed methods' bodies.
        let mut usage: HashMap<u32, u32> = HashMap::new();
        for (&m, ts) in &refs_by_method {
            if doomed.contains(&m) {
                continue;
            }
            for &v in ts {
                *usage.entry(v).or_insert(0) += 1;
            }
        }
        // toDelete = targets referenced from doomed bodies.
        let mut queue: VecDeque<u32> = VecDeque::new();
        let mut queued: HashSet<u32> = HashSet::new();
        for &m in doomed.iter() {
            if let Some(ts) = refs_by_method.get(&m) {
                for &v in ts {
                    if !doomed.contains(&v) && queued.insert(v) {
                        queue.push_back(v);
                    }
                }
            }
        }
        while let Some(m) = queue.pop_front() {
            if usage.get(&m).copied().unwrap_or(0) == 0 && !doomed.contains(&m) {
                check_method_idx(nm, m)?;
                doomed.insert(m);
                if let Some(ts) = refs_by_method.get(&m) {
                    for &v in ts {
                        if !doomed.contains(&v) && queued.insert(v) {
                            queue.push_back(v);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
