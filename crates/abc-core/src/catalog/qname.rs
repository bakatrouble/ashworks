//! Pool resolution helpers for the catalog: string/namespace/
//! multiname -> dotted names, in each historical reader's rule.

use crate::constant_pool::{C_PRIVATE_NS, ConstantPool, Multiname};
use crate::model::{MultinameIdx, NsIdx, StringIdx};

/// Pool string as lossy text (`StringIdx(0)` / miss -> `None`).
pub(crate) fn pool_str(pool: &ConstantPool, index: StringIdx) -> Option<String> {
    match pool.get_string(index.get()) {
        Some(Ok(s)) => Some(s.to_string()),
        Some(Err(_)) => pool
            .strings
            .get(index.get())
            .map(|b| String::from_utf8_lossy(b).into_owned()),
        None => None,
    }
}

/// Pool string with miss -> `""` (flex-swc `pool_string` rule).
pub(crate) fn pool_string_or_empty(pool: &ConstantPool, index: StringIdx) -> String {
    if index.is_zero() {
        return String::new();
    }
    pool_str(pool, index).unwrap_or_default()
}

/// Package string of a namespace (any non-private flavor).
pub(crate) fn namespace_package(pool: &ConstantPool, index: NsIdx) -> Option<String> {
    let (kind, name) = pool.namespace(index)?;
    if kind == C_PRIVATE_NS {
        return None;
    }
    pool_str(pool, name)
}

/// Compiler-core dotted QName: QName/QNameA qualify; a namespace-set
/// `Multiname` resolves through the first packaged (non-empty)
/// namespace; private namespaces and other shapes -> `None`.
pub(crate) fn multiname_qname(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    match pool.multiname(index)? {
        Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. } => {
            let package = namespace_package(pool, NsIdx(*ns))?;
            let name = pool_str(
                pool,
                StringIdx(match pool.multiname(index)? {
                    Multiname::QName { name, .. } | Multiname::QNameA { name, .. } => *name,
                    _ => return None,
                }),
            )?;
            Some(if package.is_empty() {
                name
            } else {
                format!("{package}.{name}")
            })
        }
        Multiname::Multiname { name, ns_set } => {
            let set = pool.ns_set(crate::model::NsSetIdx(*ns_set))?;
            let name = pool_str(pool, StringIdx(*name))?;
            for namespace in set {
                if let Some(package) = namespace_package(pool, namespace)
                    && !package.is_empty()
                {
                    return Some(format!("{package}.{name}"));
                }
            }
            None
        }
        _ => None,
    }
}

/// Bare member name of a multiname (QName/QNameA only).
pub(crate) fn multiname_name(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    match pool.multiname(index)? {
        Multiname::QName { name, .. } | Multiname::QNameA { name, .. } => {
            pool_str(pool, StringIdx(*name))
        }
        _ => None,
    }
}

/// Local part of a QName multiname (flex-swc rule: `QName` only;
/// name index 0 -> `None`; pool miss -> `Some("")`).
pub(crate) fn multiname_local(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    if index.is_zero() {
        return None;
    }
    let Multiname::QName { name, .. } = pool.multiname(index)? else {
        return None;
    };
    if *name == 0 {
        return None;
    }
    Some(pool_string_or_empty(pool, StringIdx(*name)))
}

/// Chains-rule dotted multiname (flex-swc `dotted_multiname`):
/// `QName` only, private namespace -> `None`, empty uri -> bare.
pub(crate) fn dotted_multiname(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    if index.is_zero() {
        return None;
    }
    let Multiname::QName { ns, name } = pool.multiname(index)? else {
        return None;
    };
    if *name == 0 || *ns == 0 {
        return None;
    }
    let (kind, uri_index) = pool.namespace(NsIdx(*ns))?;
    if kind == C_PRIVATE_NS {
        return None;
    }
    let uri = if uri_index.is_zero() {
        String::new()
    } else {
        pool_str(pool, uri_index)?
    };
    let local = pool_str(pool, StringIdx(*name))?;
    if local.is_empty() {
        return None;
    }
    Some(if uri.is_empty() {
        local
    } else {
        format!("{uri}.{local}")
    })
}

/// URI string of a namespace index (any kind; index 0 -> `None`,
/// name miss -> `""`).
pub(crate) fn namespace_uri(pool: &ConstantPool, index: NsIdx) -> Option<String> {
    if index.is_zero() {
        return None;
    }
    let (_, name) = pool.namespace(index)?;
    Some(pool_string_or_empty(pool, name))
}

/// Dotted multiname in QName or single-namespace-set Multiname
/// shape (flex-swc `dotted_multiname_any`).
pub(crate) fn dotted_multiname_any(pool: &ConstantPool, index: MultinameIdx) -> Option<String> {
    if let Some(dotted) = dotted_multiname(pool, index) {
        return Some(dotted);
    }
    if index.is_zero() {
        return None;
    }
    let Multiname::Multiname { ns_set, name } = pool.multiname(index)? else {
        return None;
    };
    let set = pool.ns_set(crate::model::NsSetIdx(*ns_set))?;
    let [only] = set.as_slice() else {
        return None;
    };
    let uri = namespace_uri(pool, *only)?;
    let local = pool_string_or_empty(pool, StringIdx(*name));
    if local.is_empty() {
        return None;
    }
    Some(if uri.is_empty() {
        local
    } else {
        format!("{uri}.{local}")
    })
}

/// Candidate dotted names for an interface-list multiname
/// (flex-swc `multiname_candidates`): QName/QNameA resolve through
/// their namespace; a namespace-set Multiname yields one candidate
/// per non-empty `Package` namespace in its set.
pub(crate) fn multiname_candidates(pool: &ConstantPool, index: MultinameIdx) -> Vec<String> {
    if index.is_zero() {
        return Vec::new();
    }
    let Some(entry) = pool.multiname(index) else {
        return Vec::new();
    };
    let (local, uris): (String, Vec<String>) = match entry {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => (
            pool_string_or_empty(pool, StringIdx(*name)),
            vec![namespace_uri(pool, NsIdx(*ns)).unwrap_or_default()],
        ),
        Multiname::Multiname { ns_set, name } | Multiname::MultinameA { ns_set, name } => {
            let uris = pool
                .ns_set(crate::model::NsSetIdx(*ns_set))
                .map_or_else(Vec::new, |set| {
                    set.iter()
                        .filter(|ns| {
                            pool.namespace(**ns)
                                .is_some_and(|(kind, _)| kind == crate::constant_pool::C_PACKAGE_NS)
                        })
                        .filter_map(|ns| namespace_uri(pool, *ns))
                        .filter(|uri| !uri.is_empty())
                        .collect()
                });
            (pool_string_or_empty(pool, StringIdx(*name)), uris)
        }
        _ => (String::new(), Vec::new()),
    };
    if local.is_empty() {
        return Vec::new();
    }
    if uris.is_empty() {
        return vec![local];
    }
    uris.iter().map(|uri| format!("{uri}.{local}")).collect()
}

/// Namespace URI and AVM2 kind byte of a QName multiname
/// (flex-swc `multiname_ns_kind`).
pub(crate) fn multiname_ns_kind(pool: &ConstantPool, index: MultinameIdx) -> Option<(String, u8)> {
    if index.is_zero() {
        return None;
    }
    let Multiname::QName { ns, .. } = pool.multiname(index)? else {
        return None;
    };
    let (kind, name) = pool.namespace(NsIdx(*ns))?;
    Some((pool_string_or_empty(pool, name), kind))
}
