//! Stage 5 pool-name resolution helpers for reachability
//! (see `super::reach` and `docs/workflow/optimizer-stage5.md`).

use crate::constant_pool::{ConstantPool, Multiname};

/// Resolved class name: namespace URIs + local name (raw bytes).
#[derive(Clone, Debug)]
pub(crate) struct ClassName {
    pub(crate) uris: Vec<Vec<u8>>,
    pub(crate) local: Vec<u8>,
    pub(crate) name_string: u32,
}

pub(crate) fn string_at(pool: &ConstantPool, idx: u32) -> Option<&[u8]> {
    pool.strings.get(idx as usize).map(Vec::as_slice)
}

/// Reporting label for a resolved class name: `uri::Local` when a
/// namespace URI is present, else the bare local name
/// (lossy UTF-8 — pool strings are raw bytes).
pub(crate) fn display_name(name: &ClassName) -> String {
    let local = String::from_utf8_lossy(&name.local);
    match name.uris.first() {
        Some(uri) if !uri.is_empty() => {
            format!("{}::{local}", String::from_utf8_lossy(uri))
        }
        _ => local.into_owned(),
    }
}

pub(crate) fn ns_uri(pool: &ConstantPool, ns: u32) -> Vec<u8> {
    pool.namespaces
        .get(ns as usize)
        .and_then(|&(_, name)| string_at(pool, name))
        .map_or_else(Vec::new, <[u8]>::to_vec)
}

/// Local name bytes of a multiname (base name for `TypeName`).
pub(crate) fn mn_local(pool: &ConstantPool, mn: u32) -> Option<Vec<u8>> {
    match pool.multinames.get(mn as usize)? {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name, .. }
        | Multiname::RTQNameA { name, .. }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => string_at(pool, *name).map(<[u8]>::to_vec),
        _ => None,
    }
}

pub(crate) fn is_runtime_mn(pool: &ConstantPool, mn: u32) -> bool {
    matches!(
        pool.multinames.get(mn as usize),
        Some(
            Multiname::RTQName { .. }
                | Multiname::RTQNameA { .. }
                | Multiname::RTQNameL
                | Multiname::RTQNameLA
                | Multiname::MultinameL { .. }
                | Multiname::MultinameLA { .. }
        )
    )
}

pub(crate) fn class_name(pool: &ConstantPool, mn: u32) -> Option<ClassName> {
    let (uris, name) = match pool.multinames.get(mn as usize)? {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
            (vec![ns_uri(pool, *ns)], *name)
        }
        Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
            let uris = pool
                .ns_sets
                .get(*ns_set as usize)
                .map_or_else(Vec::new, |set| {
                    set.iter().map(|&ns| ns_uri(pool, ns)).collect()
                });
            (uris, *name)
        }
        _ => return None,
    };
    Some(ClassName {
        local: string_at(pool, name)?.to_vec(),
        uris,
        name_string: name,
    })
}

/// Does reference multiname `r` name `class`?
pub(crate) fn ref_matches(pool: &ConstantPool, r: u32, class: &ClassName) -> bool {
    match pool.multinames.get(r as usize) {
        Some(Multiname::QName { ns, name } | Multiname::QNameA { ns, name }) => {
            string_at(pool, *name) == Some(class.local.as_slice())
                && class.uris.iter().any(|u| *u == ns_uri(pool, *ns))
        }
        Some(Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set }) => {
            if string_at(pool, *name) != Some(class.local.as_slice()) {
                return false;
            }
            pool.ns_sets.get(*ns_set as usize).is_some_and(|set| {
                set.iter()
                    .any(|&ns| class.uris.iter().any(|u| *u == ns_uri(pool, ns)))
            })
        }
        Some(Multiname::RTQName { name }) => string_at(pool, *name) == Some(class.local.as_slice()),
        Some(Multiname::TypeName { name, params }) => {
            ref_matches(pool, *name, class) || params.iter().any(|&p| ref_matches(pool, p, class))
        }
        _ => false,
    }
}

/// Parse a root string (`pkg::Name`, `pkg.Name`, or bare `Name`).
pub(crate) fn parse_root(root: &str) -> (Option<Vec<u8>>, Vec<u8>) {
    if let Some((uri, local)) = root.split_once("::") {
        return (Some(uri.as_bytes().to_vec()), local.as_bytes().to_vec());
    }
    let bytes = root.as_bytes();
    if let Some(at) = root.rfind('.').filter(|&at| at + 1 < root.len()) {
        return (Some(bytes[..at].to_vec()), bytes[at + 1..].to_vec());
    }
    (None, root.as_bytes().to_vec())
}

pub(crate) fn root_matches(root: &str, class: &ClassName) -> bool {
    let (uri, local) = parse_root(root);
    local == class.local
        && uri
            .as_deref()
            .is_none_or(|u| class.uris.iter().any(|cu| cu == u))
}

/// Qualified-name strings in the pool keep their class (covers
/// string-keyed lookup and metadata values). For top-level classes
/// the bare local name counts, excluding the class's own name entry.
pub(crate) fn name_referenced_by_string(pool: &ConstantPool, class: &ClassName) -> bool {
    let qualified = |form: &[u8]| pool.strings.iter().any(|s| s == form);
    let mut bare_only = true;
    for uri in &class.uris {
        if uri.is_empty() {
            continue;
        }
        bare_only = false;
        let mut colon = uri.clone();
        colon.extend_from_slice(b"::");
        colon.extend_from_slice(&class.local);
        let mut dot = uri.clone();
        dot.push(b'.');
        dot.extend_from_slice(&class.local);
        if qualified(&colon) || qualified(&dot) {
            return true;
        }
    }
    bare_only
        && pool
            .strings
            .iter()
            .enumerate()
            .any(|(i, s)| s == &class.local && i != class.name_string as usize)
}
