// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic ABC dumper: stable text independent of pool/method order.
//!
//! All pool indices resolve to text, method refs to owner names or content
//! hashes, branches to instruction indices. Methods list in canonical owner
//! order; closures follow by first referencing instruction.
use crate::codec::decode;
use crate::opcodes::Pool;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use swf::avm2::types::AbcFile;

#[must_use]
pub fn dump_abc(abc: &AbcFile) -> String {
    let pool = &abc.constant_pool;
    let class_names: Vec<String> = abc
        .instances
        .iter()
        .map(|i| crate::dump_pool::mn_text(pool, i.name))
        .collect();
    let (owner_labels, owned_order) = collect_owned(abc);
    let owned_pos: HashMap<u32, usize> = owned_order
        .iter()
        .enumerate()
        .map(|(p, &m)| (m, p))
        .collect();
    let sigs: Vec<String> = abc
        .methods
        .iter()
        .map(|m| crate::dump_pool::method_sig(pool, m))
        .collect();
    let sig_hash: Vec<u64> = sigs.iter().map(|s| hash_str(s)).collect();
    let body_by_method = body_map(abc);
    let full_hash = full_hashes(
        abc,
        &sigs,
        &owner_labels,
        &sig_hash,
        &body_by_method,
        &class_names,
    );
    let method_label = final_labels(&owner_labels, &full_hash);
    let order = canonical_order(abc, &owned_order, &owned_pos, &sig_hash, &full_hash);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "abc {}.{} methods={} classes={} scripts={} bodies={}",
        abc.major_version,
        abc.minor_version,
        abc.methods.len(),
        abc.classes.len(),
        abc.scripts.len(),
        abc.method_bodies.len()
    );
    crate::dump_code::dump_scripts(abc, &method_label, &mut out);
    crate::dump_code::dump_classes(abc, &method_label, &mut out);
    crate::dump_code::dump_methods(
        abc,
        &order,
        &sigs,
        &method_label,
        &body_by_method,
        &class_names,
        &mut out,
    );
    out
}

fn hash_str(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn collect_owned(abc: &AbcFile) -> (Vec<Option<String>>, Vec<u32>) {
    let n = abc.methods.len();
    let mut labels: Vec<Option<String>> = vec![None; n];
    let mut order: Vec<u32> = Vec::new();
    let mut claim = |m: u32, label: String| {
        if let Some(i) = crate::dump_pool::idx_usize(m) {
            if i < n && labels[i].is_none() {
                labels[i] = Some(label);
                order.push(m);
            }
        }
    };
    for (si, s) in abc.scripts.iter().enumerate() {
        claim(s.init_method.as_u30(), format!("script{si}.init"));
        for (ti, t) in s.traits.iter().enumerate() {
            if let Some(m) = crate::dump_pool::trait_method_idx(t) {
                claim(
                    m,
                    format!(
                        "script{si}.trait{ti}({}:{})",
                        crate::dump_pool::trait_kind_name(&t.kind),
                        crate::dump_pool::mn_text(&abc.constant_pool, t.name)
                    ),
                );
            }
        }
    }
    for (ci, (inst, cls)) in abc.instances.iter().zip(abc.classes.iter()).enumerate() {
        claim(
            inst.init_method.as_u30(),
            format!("class{ci}.instance.init"),
        );
        for (ti, t) in inst.traits.iter().enumerate() {
            if let Some(m) = crate::dump_pool::trait_method_idx(t) {
                claim(
                    m,
                    format!(
                        "class{ci}.instance.trait{ti}({}:{})",
                        crate::dump_pool::trait_kind_name(&t.kind),
                        crate::dump_pool::mn_text(&abc.constant_pool, t.name)
                    ),
                );
            }
        }
        claim(cls.init_method.as_u30(), format!("class{ci}.static.init"));
        for (ti, t) in cls.traits.iter().enumerate() {
            if let Some(m) = crate::dump_pool::trait_method_idx(t) {
                claim(
                    m,
                    format!(
                        "class{ci}.static.trait{ti}({}:{})",
                        crate::dump_pool::trait_kind_name(&t.kind),
                        crate::dump_pool::mn_text(&abc.constant_pool, t.name)
                    ),
                );
            }
        }
    }
    for (bi, b) in abc.method_bodies.iter().enumerate() {
        for (ti, t) in b.traits.iter().enumerate() {
            if let Some(m) = crate::dump_pool::trait_method_idx(t) {
                claim(
                    m,
                    format!(
                        "body{bi}.trait{ti}({}:{})",
                        crate::dump_pool::trait_kind_name(&t.kind),
                        crate::dump_pool::mn_text(&abc.constant_pool, t.name)
                    ),
                );
            }
        }
    }
    (labels, order)
}

fn body_map(abc: &AbcFile) -> HashMap<u32, usize> {
    let mut map = HashMap::new();
    for (bi, b) in abc.method_bodies.iter().enumerate() {
        map.entry(b.method.as_u30()).or_insert(bi);
    }
    map
}

fn full_hashes(
    abc: &AbcFile,
    sigs: &[String],
    owner_labels: &[Option<String>],
    sig_hash: &[u64],
    body_by_method: &HashMap<u32, usize>,
    class_names: &[String],
) -> Vec<u64> {
    let pool = &abc.constant_pool;
    let mut out = vec![0u64; sigs.len()];
    for (i, sig) in sigs.iter().enumerate() {
        let m = u32::try_from(i).unwrap_or(u32::MAX);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        sig.hash(&mut h);
        if let Some(&bi) = body_by_method.get(&m) {
            let body = &abc.method_bodies[bi];
            let txt = crate::dump_code::body_text(
                pool,
                abc,
                body,
                &|t| {
                    if let Some(s) = crate::dump_pool::idx_usize(t)
                        .and_then(|j| owner_labels.get(j))
                        .and_then(Option::as_ref)
                    {
                        s.clone()
                    } else if let Some(s) =
                        crate::dump_pool::idx_usize(t).and_then(|j| sig_hash.get(j))
                    {
                        format!("sig{s:016x}")
                    } else {
                        format!("<bad-method#{t}>")
                    }
                },
                class_names,
            );
            txt.hash(&mut h);
        }
        out[i] = h.finish();
    }
    out
}

fn final_labels(owner_labels: &[Option<String>], full_hash: &[u64]) -> Vec<String> {
    owner_labels
        .iter()
        .enumerate()
        .map(|(i, o)| {
            o.clone().unwrap_or_else(|| {
                format!("closure#{:016x}", full_hash.get(i).copied().unwrap_or(0))
            })
        })
        .collect()
}

fn canonical_order(
    abc: &AbcFile,
    owned_order: &[u32],
    owned_pos: &HashMap<u32, usize>,
    sig_hash: &[u64],
    full_hash: &[u64],
) -> Vec<u32> {
    let owned: HashSet<u32> = owned_pos.keys().copied().collect();
    let mut unowned: Vec<u32> = (0..abc.methods.len())
        .filter_map(|i| u32::try_from(i).ok().filter(|m| !owned.contains(m)))
        .collect();
    let first_ref = first_refs(abc, owned_pos, sig_hash);
    unowned.sort_by(|&a, &b| {
        let ka = first_ref.get(&a);
        let kb = first_ref.get(&b);
        match (ka, kb) {
            (Some((ra, ia)), Some((rb, ib))) => {
                (ra, ia, full_hash_at(full_hash, a)).cmp(&(rb, ib, full_hash_at(full_hash, b)))
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => full_hash_at(full_hash, a).cmp(&full_hash_at(full_hash, b)),
        }
    });
    let mut order = owned_order.to_vec();
    order.extend(unowned);
    order
}

fn full_hash_at(full_hash: &[u64], m: u32) -> u64 {
    crate::dump_pool::idx_usize(m)
        .and_then(|i| full_hash.get(i))
        .copied()
        .unwrap_or(0)
}

fn first_refs(
    abc: &AbcFile,
    owned_pos: &HashMap<u32, usize>,
    sig_hash: &[u64],
) -> HashMap<u32, ((u8, u64), usize)> {
    let mut best: HashMap<u32, ((u8, u64), usize)> = HashMap::new();
    for body in &abc.method_bodies {
        let rk: (u8, u64) = match owned_pos.get(&body.method.as_u30()) {
            Some(&p) => (0, p as u64),
            None => (
                1,
                crate::dump_pool::idx_usize(body.method.as_u30())
                    .and_then(|i| sig_hash.get(i))
                    .copied()
                    .unwrap_or(0),
            ),
        };
        let model = decode(&body.code, abc.minor_version);
        for (ii, ins) in model.insns.iter().enumerate() {
            for o in &ins.ops {
                if o.pool == Pool::Method && owned_pos.get(&o.value).is_none() {
                    let key = (rk, ii);
                    best.entry(o.value)
                        .and_modify(|e| *e = (*e).min(key))
                        .or_insert(key);
                }
            }
        }
    }
    best
}
