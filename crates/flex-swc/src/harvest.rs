//! Compiled-library harvests beyond superclass chains: namespace
//! definition values (`mx.core.mx_internal` → its URI), `[SkinPart]`
//! members per class, and interface class names. All read the same
//! `library.swf` ABCs as [`super::chains`]; first entry wins when the
//! driver merges maps across libraries.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;

use super::chains::{ChainsError, dotted_multiname};

/// Iterate every ABC image of a `library.swf`, running `f` per image.
fn each_abc(swf_bytes: &[u8], mut f: impl FnMut(&swf::avm2::types::AbcFile)) {
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return;
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return;
    };
    for tag in &movie.tags {
        let data: &[u8] = match tag {
            swf::Tag::DoAbc2(body) => body.data,
            swf::Tag::DoAbc(bytes) => bytes,
            _ => continue,
        };
        let Ok(abc) = flex_swf::limits::read_abc_checked(data) else {
            continue;
        };
        f(&abc);
    }
}

/// Pool string for a swf string index (`""` for index 0 / misses).
fn pool_string(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<String>,
) -> String {
    if index.0 == 0 {
        return String::new();
    }
    pool.strings
        .get(usize::try_from(index.0).ok().unwrap_or(usize::MAX) - 1)
        .map_or_else(String::new, |raw| String::from_utf8_lossy(raw).into_owned())
}

/// Local part of a QName multiname (`None` for other shapes).
fn multiname_local(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<swf::avm2::types::Multiname>,
) -> Option<String> {
    if index.0 == 0 {
        return None;
    }
    let entry = pool.multinames.get(usize::try_from(index.0).ok()? - 1)?;
    let swf::avm2::types::Multiname::QName { name, .. } = entry else {
        return None;
    };
    if name.0 == 0 {
        return None;
    }
    Some(pool_string(pool, *name))
}

/// Namespace-definition values from one `library.swf`: dotted
/// namespace name (`mx.core.mx_internal`) → URI value, from script
/// traits whose constant value is a namespace.
#[must_use]
pub fn namespace_value_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for script in &abc.scripts {
            for trait_ref in &script.traits {
                let (swf::avm2::types::TraitKind::Slot { value, .. }
                | swf::avm2::types::TraitKind::Const { value, .. }) = &trait_ref.kind
                else {
                    continue;
                };
                let Some(swf::avm2::types::DefaultValue::Namespace(ns)) = value else {
                    continue;
                };
                let Some(dotted) = dotted_multiname(pool, trait_ref.name) else {
                    continue;
                };
                let uri = namespace_uri(pool, *ns);
                if let Some(uri) = uri {
                    map.entry(dotted).or_insert(uri);
                }
            }
        }
    });
    map
}

/// URI string of a pool namespace index (any namespace kind).
fn namespace_uri(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<swf::avm2::types::Namespace>,
) -> Option<String> {
    if index.0 == 0 {
        return None;
    }
    let entry = pool.namespaces.get(usize::try_from(index.0).ok()? - 1)?;
    let s = match entry {
        swf::avm2::types::Namespace::Namespace(s)
        | swf::avm2::types::Namespace::Package(s)
        | swf::avm2::types::Namespace::PackageInternal(s)
        | swf::avm2::types::Namespace::Protected(s)
        | swf::avm2::types::Namespace::StaticProtected(s)
        | swf::avm2::types::Namespace::Explicit(s)
        | swf::avm2::types::Namespace::Private(s) => s,
    };
    Some(pool_string(pool, *s))
}

/// [`namespace_value_map_from_library_swf`] over a `.swc` path.
pub fn namespace_value_map_from_swc(path: &Path) -> Result<HashMap<String, String>, ChainsError> {
    with_library_bytes(path, namespace_value_map_from_library_swf)
}

/// Merge `other` into `map` (first entry wins).
pub fn merge_namespace_value_maps<S: BuildHasher>(
    map: &mut HashMap<String, String, S>,
    other: HashMap<String, String, S>,
) {
    for (name, uri) in other {
        map.entry(name).or_insert(uri);
    }
}

/// `[SkinPart]` members per class from one `library.swf`: dotted
/// class → `(part name, required)` in trait declaration order.
#[must_use]
pub fn skin_part_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, Vec<(String, bool)>> {
    let mut map: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            let Some(dotted) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            for trait_ref in &inst.traits {
                if !matches!(
                    trait_ref.kind,
                    swf::avm2::types::TraitKind::Slot { .. }
                        | swf::avm2::types::TraitKind::Getter { .. }
                ) {
                    continue;
                }
                let Some(required) = skin_part_required(abc, pool, trait_ref) else {
                    continue;
                };
                let Some(local) = multiname_local(pool, trait_ref.name) else {
                    continue;
                };
                let parts = map.entry(dotted.clone()).or_default();
                if !parts.iter().any(|(name, _)| name == &local) {
                    parts.push((local, required));
                }
            }
        }
    });
    map
}

/// The `[SkinPart]` `required=` flag of one trait (`None` when the
/// trait carries no `SkinPart` metadata).
fn skin_part_required(
    abc: &swf::avm2::types::AbcFile,
    pool: &swf::avm2::types::ConstantPool,
    trait_ref: &swf::avm2::types::Trait,
) -> Option<bool> {
    for index in &trait_ref.metadata {
        let entry = abc.metadata.get(index.0 as usize)?;
        if pool_string(pool, entry.name) != "SkinPart" {
            continue;
        }
        for item in &entry.items {
            if pool_string(pool, item.key) == "required" {
                return Some(pool_string(pool, item.value) == "true");
            }
        }
        return Some(false);
    }
    None
}

/// [`skin_part_map_from_library_swf`] over a `.swc` path.
pub fn skin_part_map_from_swc(
    path: &Path,
) -> Result<HashMap<String, Vec<(String, bool)>>, ChainsError> {
    with_library_bytes(path, skin_part_map_from_library_swf)
}

/// Merge `other` into `map` (first entry wins per class).
pub fn merge_skin_part_maps<S: BuildHasher>(
    map: &mut HashMap<String, Vec<(String, bool)>, S>,
    other: HashMap<String, Vec<(String, bool)>, S>,
) {
    for (class, parts) in other {
        map.entry(class).or_insert(parts);
    }
}

/// Interface class names (dotted) from one `library.swf`.
#[must_use]
pub fn interface_set_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    let mut set = HashSet::new();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            if !inst.is_interface {
                continue;
            }
            if let Some(dotted) = dotted_multiname(pool, inst.name) {
                set.insert(dotted);
            }
        }
    });
    set
}

/// [`interface_set_from_library_swf`] over a `.swc` path.
pub fn interface_set_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    with_library_bytes(path, interface_set_from_library_swf)
}

/// One compiled-library interface: dotted name → declared member names
/// (trait declaration order), direct base interface dotted names, and
/// declared method/getter return-type base names (`"*"` for untyped).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryInterface {
    pub members: Vec<String>,
    pub bases: Vec<String>,
    pub returns: std::collections::HashMap<String, String>,
}

/// Dotted name of a multiname in QName or single-namespace Multiname
/// shape (`None` otherwise): interface lists in compiled libraries
/// use the Multiname shape.
fn dotted_multiname_any(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<swf::avm2::types::Multiname>,
) -> Option<String> {
    if let Some(dotted) = dotted_multiname(pool, index) {
        return Some(dotted);
    }
    if index.0 == 0 {
        return None;
    }
    let entry = pool.multinames.get(usize::try_from(index.0).ok()? - 1)?;
    let swf::avm2::types::Multiname::Multiname {
        namespace_set,
        name,
    } = entry
    else {
        return None;
    };
    let set = pool
        .namespace_sets
        .get(usize::try_from(namespace_set.0).ok()? - 1)?;
    let [only] = set.as_slice() else {
        return None;
    };
    let uri = namespace_uri(pool, *only)?;
    let local = pool_string(pool, *name);
    if local.is_empty() {
        return None;
    }
    Some(if uri.is_empty() {
        local
    } else {
        format!("{uri}.{local}")
    })
}

/// Interface member/bases map from one `library.swf`: dotted interface
/// name → declared members and direct base interfaces.
#[must_use]
pub fn interface_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, LibraryInterface> {
    let mut map: HashMap<String, LibraryInterface> = HashMap::new();
    each_abc(swf_bytes, |abc| {
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            if !inst.is_interface {
                continue;
            }
            let Some(dotted) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            let mut info = LibraryInterface::default();
            for trait_ref in &inst.traits {
                if let Some(local) = multiname_local(pool, trait_ref.name) {
                    if !info.members.contains(&local) {
                        info.members.push(local.clone());
                    }
                    let method_idx = match &trait_ref.kind {
                        swf::avm2::types::TraitKind::Method { method, .. }
                        | swf::avm2::types::TraitKind::Getter { method, .. } => Some(method.0),
                        _ => None,
                    };
                    if let Some(mi) = method_idx.filter(|m| *m > 0)
                        && let Some(method) = abc.methods.get((mi - 1) as usize)
                    {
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
                        info.returns.entry(local).or_insert(ret);
                    }
                }
            }
            for base in &inst.interfaces {
                if let Some(dotted_base) = dotted_multiname_any(pool, *base)
                    && !info.bases.contains(&dotted_base)
                {
                    info.bases.push(dotted_base);
                }
            }
            map.entry(dotted).or_insert(info);
        }
    });
    map
}

/// [`interface_map_from_library_swf`] over a `.swc` path.
pub fn interface_map_from_swc(
    path: &Path,
) -> Result<HashMap<String, LibraryInterface>, ChainsError> {
    with_library_bytes(path, interface_map_from_library_swf)
}

/// Merge `other` into `map` (first entry wins).
pub fn merge_interface_maps<S: BuildHasher>(
    map: &mut HashMap<String, LibraryInterface, S>,
    other: HashMap<String, LibraryInterface, S>,
) {
    for (name, info) in other {
        map.entry(name).or_insert(info);
    }
}

/// Shared `.swc` → `library.swf` bytes step for the harvest maps.
fn with_library_bytes<R>(path: &Path, f: impl FnOnce(&[u8]) -> R) -> Result<R, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(f(bytes))
}
