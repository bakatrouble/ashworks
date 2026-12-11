// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pool-key helpers and script/class index queries.
use super::Valve;
use std::collections::HashSet;
use swf::avm2::types::{
    AbcFile, ConstantPool, Index, Method, Multiname, Namespace, Script, Trait, TraitKind,
};

fn ns_kind(ns: Namespace) -> u8 {
    match ns {
        Namespace::Namespace(_) => abc::constant_pool::C_NAMESPACE,
        Namespace::Package(_) => abc::constant_pool::C_PACKAGE_NS,
        Namespace::PackageInternal(_) => abc::constant_pool::C_PACKAGE_INTERNAL_NS,
        Namespace::Protected(_) => abc::constant_pool::C_PROTECTED_NS,
        Namespace::Explicit(_) => abc::constant_pool::C_EXPLICIT_NS,
        Namespace::StaticProtected(_) => abc::constant_pool::C_STATIC_PROTECTED_NS,
        Namespace::Private(_) => abc::constant_pool::C_PRIVATE_NS,
    }
}

// Pool vecs are 0-based in memory but 1-based on the wire (0 == null).
fn pool_str(pool: &ConstantPool, i: Index<String>) -> Option<&[u8]> {
    if i.as_u30() == 0 {
        return None;
    }
    pool.strings.get(i.as_u30() as usize - 1).map(Vec::as_slice)
}

fn pool_ns(pool: &ConstantPool, i: Index<Namespace>) -> Option<&Namespace> {
    if i.as_u30() == 0 {
        return None;
    }
    pool.namespaces.get(i.as_u30() as usize - 1)
}

fn pool_mn(pool: &ConstantPool, i: Index<Multiname>) -> Option<&Multiname> {
    if i.as_u30() == 0 {
        return None;
    }
    pool.multinames.get(i.as_u30() as usize - 1)
}

fn ns_string(pool: &ConstantPool, ns: Namespace) -> Option<Vec<u8>> {
    let idx = match ns {
        Namespace::Namespace(i)
        | Namespace::Package(i)
        | Namespace::PackageInternal(i)
        | Namespace::Protected(i)
        | Namespace::Explicit(i)
        | Namespace::StaticProtected(i)
        | Namespace::Private(i) => i,
    };
    pool_str(pool, idx).map(<[u8]>::to_vec)
}

fn class_key_of(pool: &ConstantPool, mn: &Multiname) -> Option<QNameKey> {
    match mn {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            let ns = pool_ns(pool, *namespace)?;
            Some((
                ns_kind(*ns),
                ns_string(pool, *ns)?,
                pool_str(pool, *name)?.to_vec(),
            ))
        }
        _ => None,
    }
}

/// A top-level trait QName: (namespace-kind tag, namespace, name).
/// Script identity for matching (covers classes AND package-level
/// functions/slots — FFDec pack identity is the same idea).
pub type QNameKey = (u8, Vec<u8>, Vec<u8>);

/// Every top-level trait QName per script. Lenient: traits whose names
/// don't resolve to QNames (generated artifacts) are skipped — they can't
/// match a wanted key by definition.
#[must_use]
pub fn script_trait_keys(pool: &ConstantPool, scripts: &[Script]) -> Vec<(usize, Vec<QNameKey>)> {
    scripts
        .iter()
        .enumerate()
        .map(|(si, script)| {
            let keys = script
                .traits
                .iter()
                .filter_map(|t| class_key_of(pool, pool_mn(pool, t.name)?))
                .collect();
            (si, keys)
        })
        .collect()
}

/// Trait QNames defined by one fresh (mxmlc-produced) ABC.
#[must_use]
pub fn fresh_classes(abc: &AbcFile) -> HashSet<QNameKey> {
    script_trait_keys(&abc.constant_pool, &abc.scripts)
        .into_iter()
        .flat_map(|(_, ks)| ks)
        .collect()
}

/// App script indices defining any of `wanted`.
#[must_use]
pub fn scripts_defining<S: std::hash::BuildHasher>(
    app: &AbcFile,
    wanted: &HashSet<QNameKey, S>,
) -> HashSet<usize> {
    let mut found = HashSet::new();
    for (si, keys) in script_trait_keys(&app.constant_pool, &app.scripts) {
        if keys.iter().any(|k| wanted.contains(k)) {
            found.insert(si);
        }
    }
    found
}

/// FFDec-compatible index compaction: `new = old - #{deleted indices below old}` — the net shift of FFDec's
/// ascending delete loop. Applied to deleted indices too (FFDec leaves `==`
/// refs in place; later removals below still shift them). Garbage (≥ 2^31,
/// pre-existing dead-code operands FFDec's signed `> index` never fires on)
/// is returned unchanged. The same rule applies on every delete/merge
/// remap operand.
#[must_use]
pub fn shift(deleted_sorted: &[usize], old: u32) -> u32 {
    crate::axis::shift_u32(deleted_sorted, old)
}

/// Method slot referenced by a trait, if any (FFDec
/// `TraitMethodGetterSetter` + `TraitFunction`).
pub(crate) fn trait_method(t: &Trait) -> Option<u32> {
    match &t.kind {
        TraitKind::Method { method, .. }
        | TraitKind::Getter { method, .. }
        | TraitKind::Setter { method, .. } => Some(method.as_u30()),
        TraitKind::Function { function, .. } => Some(function.as_u30()),
        _ => None,
    }
}

pub(crate) fn trait_method_mut(kind: &mut TraitKind) -> Option<&mut Index<Method>> {
    match kind {
        TraitKind::Method { method, .. }
        | TraitKind::Getter { method, .. }
        | TraitKind::Setter { method, .. } => Some(method),
        TraitKind::Function { function, .. } => Some(function),
        _ => None,
    }
}

pub(crate) fn check_method_idx(methods_len: usize, v: u32) -> Result<(), Valve> {
    if (v as usize) >= methods_len {
        return Err(Valve::BadMethodIndex { index: v });
    }
    Ok(())
}
