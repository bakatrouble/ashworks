// SPDX-License-Identifier: LGPL-3.0-or-later
//! Batched transplant: all replaces for one tag in a single pass.
//!
//! One clone per tag, one delete over the union of doomed scripts, then one
//! merge per fresh ABC in CLI order into the same work ABC (pools dedupe
//! against the growing pool), one script reorder, one class reorganize and
//! one verify. Atomic: any valve aborts before the caller commits.
use super::poolkeys::check_fresh_class_names;
use super::{MergeMaps, MergeReport, merge_bodies, merge_pool, merge_tables, reorganize_classes};
use crate::axis::Remap;
use crate::cast;
use crate::delete::Valve;
use crate::delete::{fresh_classes, scripts_defining};
use std::collections::{HashMap, HashSet};
use swf::avm2::types::{AbcFile, TraitKind};

/// Batched replace: `freshs` in CLI order for one app tag.
/// Returns one [`MergeReport`] per fresh, in the same order.
/// On failure returns the valve plus the fresh index that caused it
/// (index 0 for the shared delete/reorganize/verify stages).
#[expect(
    clippy::too_many_lines,
    reason = "single-pass batch orchestration: version/union/delete/merges/reorders/verify"
)]
pub fn transplant_replace_batch(
    app: &mut AbcFile,
    freshs: &[&AbcFile],
) -> Result<Vec<MergeReport>, (Valve, usize)> {
    if freshs.is_empty() {
        return Ok(Vec::new());
    }
    for (i, f) in freshs.iter().enumerate() {
        if (f.major_version, f.minor_version) != (app.major_version, app.minor_version) {
            return Err((
                Valve::VersionMismatch {
                    app: (app.major_version, app.minor_version),
                    fresh: (f.major_version, f.minor_version),
                },
                i,
            ));
        }
    }
    for (i, f) in freshs.iter().enumerate() {
        check_fresh_class_names(f).map_err(|v| (v, i))?;
    }
    // Per-file wanted keys plus the union (delete runs over the union).
    let per_wanted: Vec<HashSet<crate::delete::QNameKey>> =
        freshs.iter().map(|f| fresh_classes(f)).collect();
    let mut union: HashSet<crate::delete::QNameKey> = HashSet::new();
    for w in &per_wanted {
        union.extend(w.iter().cloned());
    }
    let union_targets = scripts_defining(app, &union);
    let per_targets: Vec<HashSet<usize>> = per_wanted
        .iter()
        .map(|w| scripts_defining(app, w))
        .collect();
    let per_old_script: Vec<Option<usize>> = per_targets
        .iter()
        .map(|t| t.iter().copied().min())
        .collect();
    let per_old_class: Vec<Option<u32>> = per_targets
        .iter()
        .map(|t| {
            let mut best: Option<u32> = None;
            for &si in t {
                for tr in &app.scripts[si].traits {
                    if let TraitKind::Class { class, .. } = &tr.kind {
                        let v = class.as_u30();
                        best = Some(best.map_or(v, |m: u32| m.min(v)));
                    }
                }
            }
            best
        })
        .collect();

    let orig_scripts = app.scripts.len();
    let orig_classes = app.classes.len();
    let mut work = app.clone();
    let del_rep = if union_targets.is_empty() {
        crate::delete::TransplantReport::default()
    } else {
        crate::delete::delete_doomed_scripts(&mut work, &union_targets).map_err(|v| (v, 0))?
    };

    // Merge every fresh in CLI order into the growing work ABC.
    let mut added_scripts: Vec<Vec<usize>> = Vec::with_capacity(freshs.len());
    let mut added_classes: Vec<Vec<usize>> = Vec::with_capacity(freshs.len());
    let mut added_methods: Vec<usize> = Vec::with_capacity(freshs.len());
    let mut added_bodies: Vec<usize> = Vec::with_capacity(freshs.len());
    for (i, fresh) in freshs.iter().enumerate() {
        let mut maps = MergeMaps::default();
        merge_pool(&mut work, fresh, &mut maps).map_err(|v| (v, i))?;
        let (scripts, classes) = merge_tables(&mut work, fresh, &mut maps).map_err(|v| (v, i))?;
        added_methods.push(maps.methods.len());
        merge_bodies(&mut work, fresh, &maps).map_err(|v| (v, i))?;
        added_bodies.push(fresh.method_bodies.len());
        added_scripts.push(scripts);
        added_classes.push(classes);
    }

    reorder_scripts(
        &mut work,
        orig_scripts,
        &union_targets,
        &per_old_script,
        &added_scripts,
    );
    reorder_classes(
        &mut work,
        app,
        orig_classes,
        &union_targets,
        &per_old_class,
        &added_classes,
    )
    .map_err(|v| (v, 0))?;
    crate::verify::verify_abc(&work, app).map_err(|v| (v, 0))?;

    // Per-file removed attribution (cheap roots; closures/nested extras go
    // to the first non-empty file so the sums match the union delete).
    let per_direct: Vec<usize> = per_targets
        .iter()
        .map(|t| {
            let mut set = HashSet::new();
            for &si in t {
                for tr in &app.scripts[si].traits {
                    if let TraitKind::Class { class, .. } = &tr.kind {
                        set.insert(class.as_u30());
                    }
                }
            }
            set.len()
        })
        .collect();
    let per_roots: Vec<usize> = per_targets
        .iter()
        .map(|t| {
            let mut set = HashSet::new();
            for &si in t {
                set.insert(app.scripts[si].init_method.as_u30());
                for tr in &app.scripts[si].traits {
                    match &tr.kind {
                        TraitKind::Method { method, .. }
                        | TraitKind::Getter { method, .. }
                        | TraitKind::Setter { method, .. } => {
                            set.insert(method.as_u30());
                        }
                        TraitKind::Function { function, .. } => {
                            set.insert(function.as_u30());
                        }
                        _ => {}
                    }
                }
            }
            // Class-owned roots for the directly owned classes.
            for &si in t {
                for tr in &app.scripts[si].traits {
                    if let TraitKind::Class { class, .. } = &tr.kind {
                        let ci = class.as_u30() as usize;
                        if let (Some(inst), Some(cls)) =
                            (app.instances.get(ci), app.classes.get(ci))
                        {
                            set.insert(inst.init_method.as_u30());
                            set.insert(cls.init_method.as_u30());
                            for tr in inst.traits.iter().chain(cls.traits.iter()) {
                                match &tr.kind {
                                    TraitKind::Method { method, .. }
                                    | TraitKind::Getter { method, .. }
                                    | TraitKind::Setter { method, .. } => {
                                        set.insert(method.as_u30());
                                    }
                                    TraitKind::Function { function, .. } => {
                                        set.insert(function.as_u30());
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            set.len()
        })
        .collect();
    let sum_direct: usize = per_direct.iter().sum();
    let sum_roots: usize = per_roots.iter().sum();
    let extra_classes = del_rep.removed_classes.saturating_sub(sum_direct);
    let extra_methods = del_rep.removed_methods.saturating_sub(sum_roots);
    let first = per_targets.iter().position(|t| !t.is_empty());

    let mut out = Vec::with_capacity(freshs.len());
    for i in 0..freshs.len() {
        let bonus = first == Some(i);
        out.push(MergeReport {
            removed_scripts: per_targets[i].len(),
            removed_classes: per_direct[i] + if bonus { extra_classes } else { 0 },
            removed_methods: per_roots[i] + if bonus { extra_methods } else { 0 },
            added_scripts: added_scripts[i].len(),
            added_classes: added_classes[i].len(),
            added_methods: added_methods[i],
            added_bodies: added_bodies[i],
        });
    }
    *app = work;
    Ok(out)
}

/// Move each file's added scripts to its first deleted script position.
/// Final order walks the original script indices: each deleted slot that
/// starts a file's block inserts that block (CLI order on ties), kept
/// scripts keep their relative order, pure additions stay at the end.
fn reorder_scripts(
    work: &mut AbcFile,
    orig_len: usize,
    union_targets: &HashSet<usize>,
    per_old: &[Option<usize>],
    added: &[Vec<usize>],
) {
    if added.iter().all(Vec::is_empty) {
        return;
    }
    let kept_len = orig_len.saturating_sub(union_targets.len());
    let mut all = std::mem::take(&mut work.scripts);
    let mut kept: Vec<_> = all.drain(..kept_len.min(all.len())).collect();
    let mut blocks: Vec<Vec<_>> = Vec::with_capacity(added.len());
    for b in added {
        let mut v = Vec::with_capacity(b.len());
        for _ in 0..b.len() {
            if all.is_empty() {
                break;
            }
            v.push(all.remove(0));
        }
        blocks.push(v);
    }
    // Leftover pure-appends (should not happen) stay at the end.
    let leftover = all;
    let mut by_pos: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, o) in per_old.iter().enumerate() {
        if let Some(p) = o {
            by_pos.entry(*p).or_default().push(i);
        }
    }
    let mut kept_queue: std::collections::VecDeque<_> = kept.drain(..).collect();
    let mut next_kept = move || kept_queue.pop_front();
    let mut rebuilt = Vec::with_capacity(orig_len + added.iter().map(Vec::len).sum::<usize>());
    for pos in 0..orig_len {
        if union_targets.contains(&pos) {
            if let Some(files) = by_pos.get(&pos) {
                for &fi in files {
                    rebuilt.append(&mut blocks[fi]);
                }
            }
        } else if let Some(s) = next_kept() {
            rebuilt.push(s);
        }
    }
    // Pure additions (no deleted slot) in CLI order.
    for (i, o) in per_old.iter().enumerate() {
        if o.is_none() {
            rebuilt.append(&mut blocks[i]);
        }
    }
    rebuilt.extend(leftover);
    work.scripts = rebuilt;
}

/// Single class reorganize: current layout is kept plus per-file blocks in
/// CLI order; desired layout interleaves blocks at their first deleted
/// class positions (CLI order on ties), kept classes keep order, pure
/// additions stay at the end.
fn reorder_classes(
    work: &mut AbcFile,
    original: &AbcFile,
    orig_len: usize,
    union_targets: &HashSet<usize>,
    per_old: &[Option<u32>],
    added: &[Vec<usize>],
) -> Result<(), Valve> {
    if added.iter().all(Vec::is_empty) {
        return Ok(());
    }
    let doomed = expanded_doomed_classes(original, union_targets)?;
    let doomed_set: HashSet<usize> = doomed.into_iter().collect();
    let kept_len = orig_len.saturating_sub(doomed_set.len());
    let total = kept_len + added.iter().map(Vec::len).sum::<usize>();
    // Current indices: kept 0..kept_len, then per-file blocks in CLI order.
    let mut cursor = kept_len;
    let mut block_of: Vec<Vec<u32>> = Vec::with_capacity(added.len());
    for b in added {
        let mut v = Vec::with_capacity(b.len());
        for _ in 0..b.len() {
            v.push(cast::to_u32(cursor));
            cursor += 1;
        }
        block_of.push(v);
    }
    let mut by_pos: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, o) in per_old.iter().enumerate() {
        if let Some(p) = o {
            by_pos.entry(*p).or_default().push(i);
        }
    }
    let mut kept_next: u32 = 0;
    let mut desired: Vec<u32> = Vec::with_capacity(total);
    for pos in 0..cast::to_u32(orig_len) {
        if doomed_set.contains(&(pos as usize)) {
            if let Some(files) = by_pos.get(&pos) {
                for &fi in files {
                    desired.extend(block_of[fi].iter().copied());
                }
            }
        } else {
            desired.push(kept_next);
            kept_next += 1;
        }
    }
    for (i, o) in per_old.iter().enumerate() {
        if o.is_none() {
            desired.extend(block_of[i].iter().copied());
        }
    }
    if desired.len() != total {
        return Err(Valve::BadClassIndex { index: u32::MAX });
    }
    let mut remap: HashMap<u32, u32> = HashMap::new();
    for (to, from) in desired.into_iter().enumerate() {
        remap.insert(from, cast::to_u32(to));
    }
    reorganize_classes(work, &Remap::permutation(&remap))?;
    Ok(())
}

/// Doomed classes for the union delete, with nested `TraitClass`
/// ownership expanded (trait-only walk; no body scans).
fn expanded_doomed_classes(
    app: &AbcFile,
    doomed_scripts: &HashSet<usize>,
) -> Result<Vec<usize>, Valve> {
    let mut out = Vec::new();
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
                out.push(ci);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    let mut seen: HashSet<usize> = out.iter().copied().collect();
    let mut queue: std::collections::VecDeque<usize> = out.iter().copied().collect();
    while let Some(ci) = queue.pop_front() {
        let (inst, cls) = (
            app.instances.get(ci).ok_or(Valve::BadClassIndex {
                index: cast::to_u32(ci),
            })?,
            app.classes.get(ci).ok_or(Valve::BadClassIndex {
                index: cast::to_u32(ci),
            })?,
        );
        for t in inst.traits.iter().chain(cls.traits.iter()) {
            if let TraitKind::Class { class, .. } = &t.kind {
                let n = class.as_u30() as usize;
                if n >= app.instances.len() {
                    return Err(Valve::BadClassIndex {
                        index: cast::to_u32(n),
                    });
                }
                if seen.insert(n) {
                    out.push(n);
                    queue.push_back(n);
                }
            }
        }
    }
    out.sort_unstable();
    Ok(out)
}
