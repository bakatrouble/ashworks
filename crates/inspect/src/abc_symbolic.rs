//! Symbolic ABC dump: stable text for one ABC unit, independent of
//! constant-pool and method-table order. Every pool index resolves
//! to text (see `abc_symbolic_pool`), methods are listed in owner
//! order and keyed by owner/content rather than index (closures by
//! a content hash and their first referencing instruction), code
//! operands are symbolic, and branches/exceptions render as
//! instruction labels.
//!
//! This is the renderer behind `dump --abc-symbolic`. It is the
//! comparison form for "same ABC meaning, different bytes": two
//! ABCs that differ only in pool/method ordering render identically.

use crate::abc_symbolic_code::{
    body_text, decode, dump_classes, dump_metadata, dump_methods, dump_scripts, method_refs,
};
use crate::abc_symbolic_pool::{
    idx_usize, method_signature, multiname_text, trait_kind_name, trait_method_index,
};
use crate::error::Error;
use crate::model::AbcRef;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use swf::avm2::read::Reader;
use swf::avm2::types::AbcFile;
use swf::avm2::types::Index;
use swf::avm2::types::Multiname;

/// Render one structured ABC unit symbolically. Infallible: garbage
/// indices render as `<bad-…>` markers instead of failing.
#[must_use]
pub fn render_symbolic_abc(abc: &AbcFile) -> String {
    let sigs: Vec<String> = abc
        .methods
        .iter()
        .map(|m| method_signature(&abc.constant_pool, m))
        .collect();
    let sig_hash: Vec<u64> = sigs.iter().map(|s| fnv1a(s.as_bytes())).collect();
    let (owners, owned_order) = collect_owners(abc);
    let owned_pos: HashMap<u32, usize> = owned_order
        .iter()
        .enumerate()
        .map(|(p, &m)| (m, p))
        .collect();
    let bodies = body_map(abc);
    let full_hash = full_hashes(abc, &sigs, &owners, &sig_hash, &bodies);
    let labels = final_labels(&owners, &full_hash);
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
    dump_metadata(abc, &mut out);
    dump_scripts(abc, &labels, &mut out);
    dump_classes(abc, &labels, &mut out);
    dump_methods(abc, &order, &sigs, &labels, &bodies, &mut out);
    out
}

/// Parse ABC payload bytes and render them symbolically.
/// Malformed input is an `Err`, never a panic.
pub fn render_symbolic_bytes(data: &[u8]) -> Result<String, Error> {
    let abc = Reader::new(data)
        .read()
        .map_err(|e| Error::Swf(format!("ABC parse: {e:?}")))?;
    Ok(render_symbolic_abc(&abc))
}

/// Render the ABC payload attached to one parsed tag unit.
pub fn render_symbolic_unit(unit: &AbcRef) -> Result<String, Error> {
    render_symbolic_bytes(&unit.data)
}

/// FNV-1a 64: deterministic across runs and processes (unlike a
/// randomized hasher), which the closure labels rely on.
fn fnv1a(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn fnv_extend(hash: u64, data: &[u8]) -> u64 {
    let mut h = hash;
    for b in data {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// First-claim owner labels in traversal order (scripts, then
/// instance/static classes, then body activation traits).
fn collect_owners(abc: &AbcFile) -> (Vec<Option<String>>, Vec<u32>) {
    let n = abc.methods.len();
    let mut labels: Vec<Option<String>> = vec![None; n];
    let mut order: Vec<u32> = Vec::new();
    let mut claim = |m: u32, label: String, labels: &mut Vec<Option<String>>| {
        if let Some(i) = idx_usize(m)
            && i < n
            && labels[i].is_none()
        {
            labels[i] = Some(label);
            order.push(m);
        }
    };
    for (si, s) in abc.scripts.iter().enumerate() {
        claim(
            s.init_method.as_u30(),
            format!("script{si}.init"),
            &mut labels,
        );
        for (ti, t) in s.traits.iter().enumerate() {
            if let Some(m) = trait_method_index(t) {
                claim(
                    m,
                    format!(
                        "script{si}.trait{ti}({}:{})",
                        trait_kind_name(&t.kind),
                        multiname_text(&abc.constant_pool, t.name)
                    ),
                    &mut labels,
                );
            }
        }
    }
    for (ci, (inst, cls)) in abc.instances.iter().zip(abc.classes.iter()).enumerate() {
        let base = class_owner_base(abc, ci, inst.name);
        claim(
            inst.init_method.as_u30(),
            format!("{base}.instance.init"),
            &mut labels,
        );
        for (ti, t) in inst.traits.iter().enumerate() {
            if let Some(m) = trait_method_index(t) {
                claim(
                    m,
                    format!(
                        "{base}.instance.trait{ti}({}:{})",
                        trait_kind_name(&t.kind),
                        multiname_text(&abc.constant_pool, t.name)
                    ),
                    &mut labels,
                );
            }
        }
        claim(
            cls.init_method.as_u30(),
            format!("{base}.static.init"),
            &mut labels,
        );
        for (ti, t) in cls.traits.iter().enumerate() {
            if let Some(m) = trait_method_index(t) {
                claim(
                    m,
                    format!(
                        "{base}.static.trait{ti}({}:{})",
                        trait_kind_name(&t.kind),
                        multiname_text(&abc.constant_pool, t.name)
                    ),
                    &mut labels,
                );
            }
        }
    }
    for (bi, b) in abc.method_bodies.iter().enumerate() {
        for (ti, t) in b.traits.iter().enumerate() {
            if let Some(m) = trait_method_index(t) {
                claim(
                    m,
                    format!(
                        "body{bi}.trait{ti}({}:{})",
                        trait_kind_name(&t.kind),
                        multiname_text(&abc.constant_pool, t.name)
                    ),
                    &mut labels,
                );
            }
        }
    }
    (labels, order)
}

/// Owner prefix for a class: its resolved name, falling back to the
/// table index only when the name does not resolve.
fn class_owner_base(abc: &AbcFile, ci: usize, name: Index<Multiname>) -> String {
    let text = multiname_text(&abc.constant_pool, name);
    if text.starts_with('<') {
        format!("class#{ci}")
    } else {
        format!("class({text})")
    }
}

fn body_map(abc: &AbcFile) -> HashMap<u32, usize> {
    let mut map = HashMap::new();
    for (bi, b) in abc.method_bodies.iter().enumerate() {
        map.entry(b.method.as_u30()).or_insert(bi);
    }
    map
}

/// Content hash per method: signature plus its rendered body with
/// method references resolved to owner labels (or signature hashes
/// for not-yet-owned targets). Stable under pool/method reordering.
fn full_hashes(
    abc: &AbcFile,
    sigs: &[String],
    owners: &[Option<String>],
    sig_hash: &[u64],
    bodies: &HashMap<u32, usize>,
) -> Vec<u64> {
    let mut out = vec![0u64; sigs.len()];
    for (i, sig) in sigs.iter().enumerate() {
        let m = u32::try_from(i).unwrap_or(u32::MAX);
        let mut h = fnv1a(sig.as_bytes());
        if let Some(&bi) = bodies.get(&m) {
            let resolve = |t: u32| -> String {
                if let Some(s) = idx_usize(t)
                    .and_then(|j| owners.get(j))
                    .and_then(Option::as_ref)
                {
                    s.clone()
                } else if let Some(s) = idx_usize(t).and_then(|j| sig_hash.get(j)) {
                    format!("sig{s:016x}")
                } else {
                    format!("<bad-method#{t}>")
                }
            };
            let txt = body_text(abc, &abc.method_bodies[bi], &resolve);
            h = fnv_extend(h, txt.as_bytes());
        }
        out[i] = h;
    }
    out
}

fn final_labels(owners: &[Option<String>], full_hash: &[u64]) -> Vec<String> {
    owners
        .iter()
        .enumerate()
        .map(|(i, o)| {
            o.clone().unwrap_or_else(|| {
                format!("closure#{:016x}", full_hash.get(i).copied().unwrap_or(0))
            })
        })
        .collect()
}

/// Owned methods in claim order, then unowned (closures) by first
/// referencing instruction in owned order, then content hash.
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
    let hash_at = |m: u32| {
        idx_usize(m)
            .and_then(|i| full_hash.get(i))
            .copied()
            .unwrap_or(0)
    };
    unowned.sort_by(|&a, &b| {
        let ka = (first_ref.get(&a).copied(), hash_at(a));
        let kb = (first_ref.get(&b).copied(), hash_at(b));
        ka.cmp(&kb)
    });
    let mut order = owned_order.to_vec();
    order.extend(unowned);
    order
}

/// Earliest (referencing-owner rank, instruction index) at which an
/// unowned method is referenced from any body.
fn first_refs(
    abc: &AbcFile,
    owned_pos: &HashMap<u32, usize>,
    sig_hash: &[u64],
) -> HashMap<u32, ((u8, u64), usize)> {
    let mut best: HashMap<u32, ((u8, u64), usize)> = HashMap::new();
    for body in &abc.method_bodies {
        let owner = body.method.as_u30();
        let rank: (u8, u64) = match owned_pos.get(&owner) {
            Some(&p) => (0, u64::try_from(p).unwrap_or(u64::MAX)),
            None => (
                1,
                idx_usize(owner)
                    .and_then(|i| sig_hash.get(i))
                    .copied()
                    .unwrap_or(0),
            ),
        };
        let (insns, _) = decode(&body.code);
        for (ii, ins) in insns.iter().enumerate() {
            let Some(op) = &ins.op else { continue };
            for target in method_refs(op) {
                if owned_pos.get(&target).is_none() {
                    let key = (rank, ii);
                    best.entry(target)
                        .and_modify(|e| *e = (*e).min(key))
                        .or_insert(key);
                }
            }
        }
    }
    best
}
