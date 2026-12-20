// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constant-pool merge with cross-ABC dedup.
use super::MergeMaps;
use super::poolkeys::{
    MNKey, canon_double, map_get, map_get_multiname, map_get_namespace, map_get_string, mn_key,
    ns_kind_tag, ns_name,
};
use crate::axis::{MultinameIx, NamespaceIx, StringIx};
use crate::cast;
use crate::delete::Valve;
use std::collections::HashMap;
use swf::avm2::types::{AbcFile, DefaultValue, Index, Multiname, Namespace};

/// Canonical NaN: FFDec dedups doubles via `Double.equals`, under which all
/// Merge fresh's constant pool into app's (dedup = find-or-append in fresh
/// order, exactly like `AVM2ConstantPool.merge`). Fills the pool maps.
pub fn merge_pool(app: &mut AbcFile, fresh: &AbcFile, maps: &mut MergeMaps) -> Result<(), Valve> {
    for m in [
        &mut maps.strings,
        &mut maps.ints,
        &mut maps.uints,
        &mut maps.doubles,
        &mut maps.namespaces,
        &mut maps.nssets,
        &mut maps.multinames,
    ] {
        m.insert(0, 0);
    }

    // Strings / ints / uints / doubles: dedup by value.
    // (Owned string keys: the app pool grows during the merge, so borrowed
    // keys would dangle on realloc.)
    merge_scalar(
        &mut app.constant_pool.strings,
        &fresh.constant_pool.strings,
        &mut maps.strings,
        |s: &Vec<u8>| s.clone(),
    );
    merge_scalar(
        &mut app.constant_pool.ints,
        &fresh.constant_pool.ints,
        &mut maps.ints,
        |&v| v,
    );
    merge_scalar(
        &mut app.constant_pool.uints,
        &fresh.constant_pool.uints,
        &mut maps.uints,
        |&v| v,
    );
    merge_scalar(
        &mut app.constant_pool.doubles,
        &fresh.constant_pool.doubles,
        &mut maps.doubles,
        |&v| canon_double(v),
    );
    merge_namespaces(app, fresh, maps)?;
    merge_nssets(app, fresh, maps)?;
    merge_multinames(app, fresh, maps)?;
    Ok(())
}

/// Dedup-merge one scalar pool (strings/ints/uints/doubles) by value key.
/// App indices are 1-based on the wire (0 == null).
fn merge_scalar<T, K>(
    app_pool: &mut Vec<T>,
    fresh_pool: &[T],
    map: &mut HashMap<u32, u32>,
    key: fn(&T) -> K,
) where
    T: Clone,
    K: Eq + std::hash::Hash,
{
    let mut by_key: HashMap<K, u32> = HashMap::new();
    for (i, v) in app_pool.iter().enumerate() {
        by_key.entry(key(v)).or_insert(cast::to_u32(i + 1));
    }
    for (i, v) in fresh_pool.iter().enumerate() {
        let wire = cast::to_u32(i + 1);
        let id = if let Some(&id) = by_key.get(&key(v)) {
            id
        } else {
            app_pool.push(v.clone());
            let id = cast::to_u32(app_pool.len());
            by_key.insert(key(v), id);
            id
        };
        map.insert(wire, id);
    }
}

/// Namespaces: dedup by (kind, name) — except Private, always appended.
pub(crate) fn merge_namespaces(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(), Valve> {
    let mut by_ns: HashMap<(u8, u32), u32> = HashMap::new();
    for (i, ns) in app.constant_pool.namespaces.iter().enumerate() {
        by_ns
            .entry((ns_kind_tag(*ns), ns_name(*ns).as_u30()))
            .or_insert(cast::to_u32(i + 1));
    }
    for (i, ns) in fresh.constant_pool.namespaces.iter().enumerate() {
        let wire = cast::to_u32(i + 1);
        let fresh_name = ns_name(*ns).as_u30();
        let app_name = if fresh_name == 0 {
            0
        } else {
            u32::from(map_get_string(&maps.strings, StringIx::from(fresh_name))?)
        };
        let kind = ns_kind_tag(*ns);
        let id = if kind == ash_abc_core::constant_pool::C_PRIVATE_NS {
            app.constant_pool
                .namespaces
                .push(ns_with_name(*ns, app_name));
            cast::to_u32(app.constant_pool.namespaces.len())
        } else if let Some(&id) = by_ns.get(&(kind, app_name)) {
            id
        } else {
            app.constant_pool
                .namespaces
                .push(ns_with_name(*ns, app_name));
            let id = cast::to_u32(app.constant_pool.namespaces.len());
            by_ns.insert((kind, app_name), id);
            id
        };
        maps.namespaces.insert(wire, id);
    }
    Ok(())
}

/// Namespace sets: dedup by mapped content.
pub(crate) fn merge_nssets(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(), Valve> {
    let mut by_nss: HashMap<Vec<u32>, u32> = HashMap::new();
    for (i, nss) in app.constant_pool.namespace_sets.iter().enumerate() {
        by_nss
            .entry(nss.iter().map(swf::avm2::types::Index::as_u30).collect())
            .or_insert(cast::to_u32(i + 1));
    }
    for (i, nss) in fresh.constant_pool.namespace_sets.iter().enumerate() {
        let wire = cast::to_u32(i + 1);
        let mut mapped = Vec::with_capacity(nss.len());
        for ns in nss {
            mapped.push(u32::from(map_get_namespace(
                &maps.namespaces,
                NamespaceIx::from(ns.as_u30()),
            )?));
        }
        let id = if let Some(&id) = by_nss.get(&mapped) {
            id
        } else {
            app.constant_pool
                .namespace_sets
                .push(mapped.iter().map(|&v| Index::new(v)).collect());
            let id = cast::to_u32(app.constant_pool.namespace_sets.len());
            by_nss.insert(mapped, id);
            id
        };
        maps.nssets.insert(wire, id);
    }
    Ok(())
}

/// Multinames: dedup by mapped structure.
pub(crate) fn merge_multinames(
    app: &mut AbcFile,
    fresh: &AbcFile,
    maps: &mut MergeMaps,
) -> Result<(), Valve> {
    let mut by_mn: HashMap<MNKey, u32> = HashMap::new();
    for (i, mn) in app.constant_pool.multinames.iter().enumerate() {
        by_mn.entry(mn_key(mn)).or_insert(cast::to_u32(i + 1));
    }
    for (i, mn) in fresh.constant_pool.multinames.iter().enumerate() {
        let wire = cast::to_u32(i + 1);
        let mapped = map_multiname(mn, maps)?;
        let id = if let Some(&id) = by_mn.get(&mn_key(&mapped)) {
            id
        } else {
            app.constant_pool.multinames.push(mapped.clone());
            let id = cast::to_u32(app.constant_pool.multinames.len());
            by_mn.insert(mn_key(&mapped), id);
            id
        };
        maps.multinames.insert(wire, id);
    }
    Ok(())
}

fn ns_with_name(ns: Namespace, name: u32) -> Namespace {
    let i = Index::new(name);
    match ns {
        Namespace::Namespace(_) => Namespace::Namespace(i),
        Namespace::Package(_) => Namespace::Package(i),
        Namespace::PackageInternal(_) => Namespace::PackageInternal(i),
        Namespace::Protected(_) => Namespace::Protected(i),
        Namespace::Explicit(_) => Namespace::Explicit(i),
        Namespace::StaticProtected(_) => Namespace::StaticProtected(i),
        Namespace::Private(_) => Namespace::Private(i),
    }
}

/// Remap a method default value through the pool maps (FFDec ValueKind switch).
pub(crate) fn map_default(v: DefaultValue, maps: &MergeMaps) -> Result<DefaultValue, Valve> {
    Ok(match v {
        DefaultValue::Undefined | DefaultValue::True | DefaultValue::False | DefaultValue::Null => {
            v
        }
        DefaultValue::String(i) => DefaultValue::String(Index::new(u32::from(map_get_string(
            &maps.strings,
            StringIx::from(i.as_u30()),
        )?))),
        DefaultValue::Int(i) => {
            DefaultValue::Int(Index::new(map_get(&maps.ints, "int", i.as_u30())?))
        }
        DefaultValue::Uint(i) => {
            DefaultValue::Uint(Index::new(map_get(&maps.uints, "uint", i.as_u30())?))
        }
        DefaultValue::Double(i) => {
            DefaultValue::Double(Index::new(map_get(&maps.doubles, "double", i.as_u30())?))
        }
        DefaultValue::Namespace(i) => DefaultValue::Namespace(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::Package(i) => DefaultValue::Package(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::PackageInternal(i) => DefaultValue::PackageInternal(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::Protected(i) => DefaultValue::Protected(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::Explicit(i) => DefaultValue::Explicit(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::StaticProtected(i) => DefaultValue::StaticProtected(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
        DefaultValue::Private(i) => DefaultValue::Private(Index::new(u32::from(
            map_get_namespace(&maps.namespaces, NamespaceIx::from(i.as_u30()))?,
        ))),
    })
}

pub(crate) fn map_multiname(mn: &Multiname, maps: &MergeMaps) -> Result<Multiname, Valve> {
    let ms = |v: u32| {
        if v == 0 {
            Ok(0)
        } else {
            map_get_string(&maps.strings, StringIx::from(v)).map(u32::from)
        }
    };
    let ns = |v: u32| {
        if v == 0 {
            Ok(0)
        } else {
            map_get_namespace(&maps.namespaces, NamespaceIx::from(v)).map(u32::from)
        }
    };
    let nss = |v: u32| {
        if v == 0 {
            Ok(0)
        } else {
            map_get(&maps.nssets, "nsset", v)
        }
    };
    let mnm = |v: u32| {
        if v == 0 {
            Ok(0)
        } else {
            map_get_multiname(&maps.multinames, MultinameIx::from(v)).map(u32::from)
        }
    };
    Ok(match mn {
        Multiname::QName { namespace, name } => Multiname::QName {
            namespace: Index::new(ns(namespace.as_u30())?),
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::QNameA { namespace, name } => Multiname::QNameA {
            namespace: Index::new(ns(namespace.as_u30())?),
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::RTQName { name } => Multiname::RTQName {
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::RTQNameA { name } => Multiname::RTQNameA {
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::RTQNameL => Multiname::RTQNameL,
        Multiname::RTQNameLA => Multiname::RTQNameLA,
        Multiname::Multiname {
            namespace_set,
            name,
        } => Multiname::Multiname {
            namespace_set: Index::new(nss(namespace_set.as_u30())?),
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::MultinameA {
            namespace_set,
            name,
        } => Multiname::MultinameA {
            namespace_set: Index::new(nss(namespace_set.as_u30())?),
            name: Index::new(ms(name.as_u30())?),
        },
        Multiname::MultinameL { namespace_set } => Multiname::MultinameL {
            namespace_set: Index::new(nss(namespace_set.as_u30())?),
        },
        Multiname::MultinameLA { namespace_set } => Multiname::MultinameLA {
            namespace_set: Index::new(nss(namespace_set.as_u30())?),
        },
        Multiname::TypeName {
            base_type,
            parameters,
        } => Multiname::TypeName {
            base_type: Index::new(mnm(base_type.as_u30())?),
            parameters: parameters
                .iter()
                .map(|p| mnm(p.as_u30()).map(Index::new))
                .collect::<Result<Vec<_>, _>>()?,
        },
    })
}
