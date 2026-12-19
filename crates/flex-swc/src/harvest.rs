//! Compiled-library harvests beyond superclass chains: namespace
//! definition values (`mx.core.mx_internal` → its URI), `[SkinPart]`
//! members per class, and interface class names. All read the same
//! lazily built [`abc_core::catalog::ClassCatalog`] over one
//! `library.swf` (FLEX-296); first entry wins when the driver
//! merges maps across libraries.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;

use super::chains::ChainsError;

/// Build the class catalog of one `library.swf` image: decompress,
/// collect ABC payloads in tag order, decode through the unified
/// model. Undecodable payloads are skipped (historical reader
/// behaviour). One build serves every harvest projection.
#[must_use]
pub fn class_catalog_from_library_swf(swf_bytes: &[u8]) -> abc_core::catalog::ClassCatalog {
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return abc_core::catalog::ClassCatalog::default();
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return abc_core::catalog::ClassCatalog::default();
    };
    let payloads: Vec<&[u8]> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(body) => Some(body.data),
            swf::Tag::DoAbc(bytes) => Some(&bytes[..]),
            _ => None,
        })
        .collect();
    abc_core::catalog::ClassCatalog::from_payloads(&payloads)
}

/// [`class_catalog_from_library_swf`] over a `.swc` path.
pub fn class_catalog_from_swc(path: &Path) -> Result<abc_core::catalog::ClassCatalog, ChainsError> {
    with_library_bytes(path, class_catalog_from_library_swf)
}

/// Namespace-definition values from one `library.swf`: dotted
/// namespace name (`mx.core.mx_internal`) → URI value, from script
/// traits whose constant value is a namespace.
#[must_use]
pub fn namespace_value_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    namespace_value_map_from_catalog(&catalog)
}

/// Project namespace-definition values from a built catalog.
#[must_use]
pub fn namespace_value_map_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for (name, uri) in catalog.namespace_values() {
        map.entry(name.clone()).or_insert_with(|| uri.clone());
    }
    map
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
    let catalog = class_catalog_from_library_swf(swf_bytes);
    let mut map: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for class in catalog.classes() {
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        for (local, required) in &class.skin_parts {
            let parts = map.entry(dotted.clone()).or_default();
            if !parts.iter().any(|(name, _)| name == local) {
                parts.push((local.clone(), *required));
            }
        }
    }
    map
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
    let catalog = class_catalog_from_library_swf(swf_bytes);
    let mut set = HashSet::new();
    for class in catalog.classes() {
        if class.is_interface
            && let Some(dotted) = &class.qname_swc
        {
            set.insert(dotted.clone());
        }
    }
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

/// Interface member/bases map from one `library.swf`: dotted interface
/// name → declared members and direct base interfaces.
#[must_use]
pub fn interface_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, LibraryInterface> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    interface_map_from_catalog(&catalog)
}

#[must_use]
pub fn interface_map_from_catalog(
    catalog: &abc_core::catalog::ClassCatalog,
) -> HashMap<String, LibraryInterface> {
    let mut map: HashMap<String, LibraryInterface> = HashMap::new();
    for class in catalog.classes() {
        if !class.is_interface {
            continue;
        }
        let Some(dotted) = &class.qname_swc else {
            continue;
        };
        let mut info = LibraryInterface {
            members: class.interface_members.clone(),
            bases: Vec::new(),
            returns: HashMap::new(),
        };
        for (local, ret) in &class.member_returns {
            info.returns
                .entry(local.clone())
                .or_insert_with(|| ret.clone());
        }
        for cand in &class.interface_candidates {
            if !info.bases.contains(cand) {
                info.bases.push(cand.clone());
            }
        }
        map.entry(dotted.clone()).or_insert(info);
    }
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
pub(crate) fn with_library_bytes<R>(
    path: &Path,
    f: impl FnOnce(&[u8]) -> R,
) -> Result<R, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(f(bytes))
}
