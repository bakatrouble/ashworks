// SPDX-License-Identifier: LGPL-3.0-or-later
//! PoolDomain-key helpers: canonical keys and per-pool index maps.
use super::MergeMaps;
use crate::axis::{ClassIx, MethodIx, MultinameIx, NamespaceIx, Remap, StringIx};
use crate::delete::Valve;
use ash_abc_core::operands::PoolDomain;
use std::collections::HashMap;
use swf::avm2::types::{AbcFile, Class, Index, Method, Multiname, Namespace, TraitKind};

/// Valve: a fresh script defines a class under a non-QName multiname
/// (mxmlc never emits those; FFDec's merge refuses them too). Lenient
/// key resolution in `fresh_classes` merely skips such traits when
/// computing delete targets, so without this check the class would be
/// silently appended instead. Unresolvable indices are left to the
/// merge's `BadFreshIndex` valve.
pub(crate) fn check_fresh_class_names(fresh: &AbcFile) -> Result<(), Valve> {
    for script in &fresh.scripts {
        for t in &script.traits {
            if !matches!(t.kind, TraitKind::Class { .. }) {
                continue;
            }
            let wire = t.name.as_u30();
            if wire == 0 {
                continue;
            }
            let idx = usize::try_from(wire - 1).unwrap_or(usize::MAX);
            let mn = fresh.constant_pool.multinames.get(idx);
            match mn {
                Some(Multiname::QName { .. } | Multiname::QNameA { .. }) | None => {}
                Some(_) => return Err(Valve::WeirdClassName),
            }
        }
    }
    Ok(())
}

/// NaNs are equal. Keying by raw bits would keep distinct NaN payloads
/// apart and diverge from FFDec's pool.
pub(crate) fn canon_double(v: f64) -> u64 {
    if v.is_nan() {
        0x7ff8_0000_0000_0000u64
    } else {
        v.to_bits()
    }
}

pub(crate) fn ns_kind_tag(ns: Namespace) -> u8 {
    match ns {
        Namespace::Namespace(_) => ash_abc_core::constant_pool::C_NAMESPACE,
        Namespace::Package(_) => ash_abc_core::constant_pool::C_PACKAGE_NS,
        Namespace::PackageInternal(_) => ash_abc_core::constant_pool::C_PACKAGE_INTERNAL_NS,
        Namespace::Protected(_) => ash_abc_core::constant_pool::C_PROTECTED_NS,
        Namespace::Explicit(_) => ash_abc_core::constant_pool::C_EXPLICIT_NS,
        Namespace::StaticProtected(_) => ash_abc_core::constant_pool::C_STATIC_PROTECTED_NS,
        Namespace::Private(_) => ash_abc_core::constant_pool::C_PRIVATE_NS,
    }
}

pub(crate) fn ns_name(ns: Namespace) -> Index<String> {
    match ns {
        Namespace::Namespace(i)
        | Namespace::Package(i)
        | Namespace::PackageInternal(i)
        | Namespace::Protected(i)
        | Namespace::Explicit(i)
        | Namespace::StaticProtected(i)
        | Namespace::Private(i) => i,
    }
}

/// Structural multiname key with *mapped* (app-side) indices.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MNKey {
    QName(bool, u32, u32),
    RTQName(bool, u32),
    RTQNameL(bool),
    MName(bool, u32, u32),
    MNameL(bool, u32),
    TypeName(u32, Vec<u32>),
}

pub(crate) fn mn_key(mn: &Multiname) -> MNKey {
    match mn {
        Multiname::QName { namespace, name } => {
            MNKey::QName(false, namespace.as_u30(), name.as_u30())
        }
        Multiname::QNameA { namespace, name } => {
            MNKey::QName(true, namespace.as_u30(), name.as_u30())
        }
        Multiname::RTQName { name } => MNKey::RTQName(false, name.as_u30()),
        Multiname::RTQNameA { name } => MNKey::RTQName(true, name.as_u30()),
        Multiname::RTQNameL => MNKey::RTQNameL(false),
        Multiname::RTQNameLA => MNKey::RTQNameL(true),
        Multiname::Multiname {
            namespace_set,
            name,
        } => MNKey::MName(false, namespace_set.as_u30(), name.as_u30()),
        Multiname::MultinameA {
            namespace_set,
            name,
        } => MNKey::MName(true, namespace_set.as_u30(), name.as_u30()),
        Multiname::MultinameL { namespace_set } => MNKey::MNameL(false, namespace_set.as_u30()),
        Multiname::MultinameLA { namespace_set } => MNKey::MNameL(true, namespace_set.as_u30()),
        Multiname::TypeName {
            base_type,
            parameters,
        } => MNKey::TypeName(
            base_type.as_u30(),
            parameters
                .iter()
                .map(swf::avm2::types::Index::as_u30)
                .collect(),
        ),
    }
}

pub(crate) fn pool_map_for(maps: &MergeMaps, pool: PoolDomain) -> Option<&HashMap<u32, u32>> {
    Some(match pool {
        PoolDomain::String => &maps.strings,
        PoolDomain::Int => &maps.ints,
        PoolDomain::UInt => &maps.uints,
        PoolDomain::Double => &maps.doubles,
        PoolDomain::Namespace => &maps.namespaces,
        PoolDomain::Multiname => &maps.multinames,
        PoolDomain::Method => &maps.methods,
        PoolDomain::Class => &maps.classes,
        PoolDomain::Raw
        | PoolDomain::Unsupported
        | PoolDomain::NamespaceSet
        | PoolDomain::Metadata => return None,
    })
}

/// Axis-typed [`Remap`] view over one pool map (`None` for raw pools).
pub(crate) fn pool_remap_for(maps: &MergeMaps, pool: PoolDomain) -> Option<Remap<'_>> {
    Some(match pool {
        PoolDomain::String => maps.strings_remap(),
        PoolDomain::Int => Remap::pool(&maps.ints),
        PoolDomain::UInt => Remap::pool(&maps.uints),
        PoolDomain::Double => Remap::pool(&maps.doubles),
        PoolDomain::Namespace => maps.namespaces_remap(),
        PoolDomain::Multiname => maps.multinames_remap(),
        PoolDomain::Method => maps.methods_remap(),
        PoolDomain::Class => maps.classes_remap(),
        PoolDomain::Raw
        | PoolDomain::Unsupported
        | PoolDomain::NamespaceSet
        | PoolDomain::Metadata => return None,
    })
}

pub(crate) fn map_get(map: &HashMap<u32, u32>, what: &'static str, v: u32) -> Result<u32, Valve> {
    map.get(&v)
        .copied()
        .ok_or(Valve::BadFreshIndex { what, value: v })
}

/// Typed pool lookups: an axis mix-up is a compile error.
pub(crate) fn map_get_string(map: &HashMap<u32, u32>, v: StringIx) -> Result<StringIx, Valve> {
    map_get(map, "string", u32::from(v)).map(StringIx::from)
}

pub(crate) fn map_get_namespace(
    map: &HashMap<u32, u32>,
    v: NamespaceIx,
) -> Result<NamespaceIx, Valve> {
    map_get(map, "namespace", u32::from(v)).map(NamespaceIx::from)
}

pub(crate) fn map_get_multiname(
    map: &HashMap<u32, u32>,
    v: MultinameIx,
) -> Result<MultinameIx, Valve> {
    map_get(map, "multiname", u32::from(v)).map(MultinameIx::from)
}

pub(crate) fn map_get_method(map: &HashMap<u32, u32>, v: MethodIx) -> Result<MethodIx, Valve> {
    map_get(map, "method", u32::from(v)).map(MethodIx::from)
}

pub(crate) fn map_get_class(map: &HashMap<u32, u32>, v: ClassIx) -> Result<ClassIx, Valve> {
    map_get(map, "class", u32::from(v)).map(ClassIx::from)
}

/// Short index builders: fresh-wire `v` through the axis-typed map.
/// One line at the call site, so table merges stay compact.
pub(crate) fn idx_string(maps: &MergeMaps, v: u32) -> Result<Index<String>, Valve> {
    map_get_string(&maps.strings, StringIx::from(v))
        .map(u32::from)
        .map(Index::new)
}

pub(crate) fn idx_namespace(maps: &MergeMaps, v: u32) -> Result<Index<Namespace>, Valve> {
    map_get_namespace(&maps.namespaces, NamespaceIx::from(v))
        .map(u32::from)
        .map(Index::new)
}

pub(crate) fn idx_multiname(maps: &MergeMaps, v: u32) -> Result<Index<Multiname>, Valve> {
    map_get_multiname(&maps.multinames, MultinameIx::from(v))
        .map(u32::from)
        .map(Index::new)
}

pub(crate) fn idx_method(maps: &MergeMaps, v: u32) -> Result<Index<Method>, Valve> {
    map_get_method(&maps.methods, MethodIx::from(v))
        .map(u32::from)
        .map(Index::new)
}

pub(crate) fn idx_class(maps: &MergeMaps, v: u32) -> Result<Index<Class>, Valve> {
    map_get_class(&maps.classes, ClassIx::from(v))
        .map(u32::from)
        .map(Index::new)
}

/// One code operand through the axis-typed [`Remap`]: `Ok(None)` keeps,
/// `Ok(Some(n))` rewrites (already equality-folded), `Err` valves.
pub(crate) fn map_code_operand(
    maps: &MergeMaps,
    pool: PoolDomain,
    value: u32,
) -> Result<Option<u32>, Valve> {
    let Some(remap) = pool_remap_for(maps, pool) else {
        return Ok(None);
    };
    let (mapped, what) = match pool {
        PoolDomain::String => (
            remap.apply_string(StringIx::from(value)).map(u32::from),
            "string",
        ),
        PoolDomain::Namespace => (
            remap
                .apply_namespace(NamespaceIx::from(value))
                .map(u32::from),
            "namespace",
        ),
        PoolDomain::Multiname => (
            remap
                .apply_multiname(MultinameIx::from(value))
                .map(u32::from),
            "multiname",
        ),
        PoolDomain::Method => (
            remap.apply_method(MethodIx::from(value)).map(u32::from),
            "method",
        ),
        PoolDomain::Class => (
            remap.apply_class(ClassIx::from(value)).map(u32::from),
            "class",
        ),
        PoolDomain::Int | PoolDomain::UInt | PoolDomain::Double => {
            let what = match pool {
                PoolDomain::Int => "int",
                PoolDomain::UInt => "uint",
                _ => "double",
            };
            return pool_map_for(maps, pool)
                .and_then(|m| m.get(&value).copied())
                .map_or_else(
                    || Err(Valve::BadFreshIndex { what, value }),
                    |n| Ok((n != value).then_some(n)),
                );
        }
        PoolDomain::Raw
        | PoolDomain::Unsupported
        | PoolDomain::NamespaceSet
        | PoolDomain::Metadata => return Ok(None),
    };
    mapped.map_or_else(
        || Err(Valve::BadFreshIndex { what, value }),
        |n| Ok((n != value).then_some(n)),
    )
}
