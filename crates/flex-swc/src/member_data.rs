//! Per-type member-return harvest: declared method/getter return
//! base names and implemented-interface edges for every compiled
//! library type (classes and interfaces).

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::path::Path;

use super::chains::{ChainsError, dotted_multiname};
use super::harvest::each_abc;
use super::harvest::{
    dotted_multiname_any, multiname_local, namespace_uri, pool_string, with_library_bytes,
};

/// Dotted type → member name → declared return base name (`"*"` untyped).
pub type MemberReturns = HashMap<String, HashMap<String, String>>;
/// Dotted class → implemented interface dotted names (candidates).
pub type ImplementsMap = HashMap<String, Vec<String>>;

/// Declared return-type base name (`"*"` for untyped) of a method/getter
/// trait: `(member local name, return base name)`.
pub(crate) fn declared_return(
    abc: &swf::avm2::types::AbcFile,
    pool: &swf::avm2::types::ConstantPool,
    trait_ref: &swf::avm2::types::Trait,
) -> Option<(String, String)> {
    let local = multiname_local(pool, trait_ref.name)?;
    let method_idx = match &trait_ref.kind {
        swf::avm2::types::TraitKind::Method { method, .. }
        | swf::avm2::types::TraitKind::Getter { method, .. } => method.0,
        _ => return None,
    };
    if method_idx == 0 {
        return None;
    }
    // `Trait.method` is a 0-based index into `abc.methods` (the reader
    // indexes the Vec directly in `read.rs`, both for bodies and traits).
    let method = abc.methods.get(method_idx as usize)?;
    let ret = if method.return_type.0 == 0 {
        "*".to_string()
    } else {
        multiname_local(pool, method.return_type)
            .or_else(|| {
                dotted_multiname_any(pool, method.return_type)
                    .map(|d| d.rsplit('.').next().unwrap_or(&d).to_string())
            })
            .unwrap_or_else(|| "*".to_string())
    };
    Some((local, ret))
}

/// Candidate dotted names for an interface-list multiname: a `QName`
/// resolves exactly; a scope-set `Multiname` (the shape compiled
/// libraries use for `interfaces`/`extends` lists) yields one candidate
/// per non-empty `Package` namespace in its set — exactly one names a
/// real interface, and map lookups reject the rest.
pub(crate) fn multiname_candidates(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<swf::avm2::types::Multiname>,
) -> Vec<String> {
    if index.0 == 0 {
        return Vec::new();
    }
    let Some(entry) = pool
        .multinames
        .get(usize::try_from(index.0).ok().unwrap_or(usize::MAX) - 1)
    else {
        return Vec::new();
    };
    let (local, uris): (String, Vec<String>) = match entry {
        swf::avm2::types::Multiname::QName { namespace, name }
        | swf::avm2::types::Multiname::QNameA { namespace, name } => (
            pool_string(pool, *name),
            vec![namespace_uri(pool, *namespace).unwrap_or_default()],
        ),
        swf::avm2::types::Multiname::Multiname {
            namespace_set,
            name,
            ..
        }
        | swf::avm2::types::Multiname::MultinameA {
            namespace_set,
            name,
            ..
        } => {
            let uris = pool
                .namespace_sets
                .get(usize::try_from(namespace_set.0).ok().unwrap_or(usize::MAX) - 1)
                .map_or_else(Vec::new, |set| {
                    set.iter()
                        .filter(|ns| {
                            matches!(
                                pool.namespaces
                                    .get(usize::try_from(ns.0).ok().unwrap_or(usize::MAX) - 1),
                                Some(swf::avm2::types::Namespace::Package(_))
                            )
                        })
                        .filter_map(|ns| namespace_uri(pool, *ns))
                        .filter(|uri| !uri.is_empty())
                        .collect::<Vec<_>>()
                });
            (pool_string(pool, *name), uris)
        }
        _ => (String::new(), Vec::new()),
    };
    if local.is_empty() {
        return Vec::new();
    }
    if uris.is_empty() {
        return vec![local];
    }
    uris.iter()
        .map(|uri| format!("{uri}.{local}"))
        .collect::<Vec<_>>()
}

/// Interface member/bases map from one `library.swf`: dotted interface
/// name → declared members and direct base interfaces.
#[must_use]
pub fn member_data_from_library_swf(swf_bytes: &[u8]) -> (MemberReturns, ImplementsMap) {
    let mut returns: MemberReturns = HashMap::new();
    let mut implements: ImplementsMap = HashMap::new();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            let Some(dotted) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            for trait_ref in &inst.traits {
                if let Some((local, ret)) = declared_return(abc, pool, trait_ref) {
                    returns
                        .entry(dotted.clone())
                        .or_default()
                        .entry(local)
                        .or_insert(ret);
                }
            }
            if !inst.is_interface {
                let mut ifaces: Vec<String> = Vec::new();
                for b in &inst.interfaces {
                    for cand in multiname_candidates(pool, *b) {
                        if !ifaces.contains(&cand) {
                            ifaces.push(cand);
                        }
                    }
                }
                if !ifaces.is_empty() {
                    implements.entry(dotted).or_insert(ifaces);
                }
            }
        }
    });
    (returns, implements)
}

/// [`member_data_from_library_swf`] over a `.swc` path.
pub fn member_data_from_swc(path: &Path) -> Result<(MemberReturns, ImplementsMap), ChainsError> {
    with_library_bytes(path, member_data_from_library_swf)
}

/// Merge `other` member returns into `map` (first entry per member wins).
pub fn merge_member_return_maps<S: BuildHasher + Default>(
    map: &mut HashMap<String, HashMap<String, String, S>, S>,
    other: HashMap<String, HashMap<String, String, S>, S>,
) {
    for (dotted, members) in other {
        let entry = map
            .entry(dotted)
            .or_insert_with(|| HashMap::with_hasher(S::default()));
        for (member, ret) in members {
            entry.entry(member).or_insert(ret);
        }
    }
}

/// Merge `other` implements edges into `map` (first entry per class wins).
pub fn merge_implements_maps<S: BuildHasher>(
    map: &mut HashMap<String, Vec<String>, S>,
    other: HashMap<String, Vec<String>, S>,
) {
    for (dotted, ifaces) in other {
        map.entry(dotted).or_insert(ifaces);
    }
}
