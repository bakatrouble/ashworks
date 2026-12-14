//! Class-inheritance chains from compiled SWC libraries.
//!
//! Port of the `resolveInheritance` oracle the ASC backend reads through
//! the SWC context: `TypeValue.baseclass` links for `flash.*` (and any
//! other compiled) classes. The reference script-init/cinit dances open
//! one scope per base-class link (most-ancestral first, direct base
//! included), so the emitter needs the full chain, not just the direct
//! base the source text names.
//!
//! Entry: [`superclass_map_from_library_swf`] (raw `library.swf` bytes,
//! e.g. via [`crate::SwcArchive::library_bytes`]) and
//! [`superclass_map_from_swc`] (path convenience). Chains resolve with
//! [`chain_for`] (most-ancestral-first, direct base included) and
//! [`dotted_super`] (single hop).

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::Path;

/// Compile error surface for chain extraction (I/O, ZIP, SWF decode).
#[derive(Debug, thiserror::Error)]
pub enum ChainsError {
    /// The SWC file could not be opened or read.
    #[error("{0}")]
    Io(String),
    /// The SWC ZIP (or its `library.swf`) could not be decoded.
    #[error("{0}")]
    Archive(String),
    /// The embedded SWF/ABC payloads could not be decoded.
    #[error("{0}")]
    Swf(String),
}

/// `dotted class -> dotted super` over one `library.swf` image.
///
/// Names are dot-form (`flash.display.Sprite`); a class with no recorded
/// super (script-level `Object`, interfaces, `*` supers) is absent from
/// the map. Only `QName` instance/super names resolve (runtime names
/// never occur in compiled libraries); anything else is skipped, never
/// an error.
#[must_use]
pub fn superclass_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return map;
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return map;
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
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            let Some(name) = dotted_multiname(pool, inst.name) else {
                continue;
            };
            if let Some(super_name) = dotted_multiname(pool, inst.super_name) {
                map.insert(name, super_name);
            }
        }
    }
    map
}

/// Dotted names of the dynamic (unsealed) classes in one
/// `library.swf` image: an instance without the sealed flag
/// accepts dynamic properties (`ActionBlockEmitter.java:738-739`
/// sets `CLASS_FLAG_sealed` exactly when the class is not dynamic),
/// so member accesses on such receivers resolve over the scope
/// namespace set instead of a public QName. Interfaces are sealed
/// and never land here. Undecodable payloads yield an empty set.
#[must_use]
pub fn dynamic_classes_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return set;
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return set;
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
        let pool = &abc.constant_pool;
        for inst in &abc.instances {
            if inst.is_sealed {
                continue;
            }
            if let Some(name) = dotted_multiname(pool, inst.name) {
                set.insert(name);
            }
        }
    }
    set
}

/// [`dynamic_classes_from_library_swf`] over a `.swc` file path.
pub fn dynamic_classes_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(dynamic_classes_from_library_swf(bytes))
}

/// [`superclass_map_from_library_swf`] over a `.swc` file path.
///
/// Missing files, missing `library.swf` entries and undecodable payloads
/// are errors (the caller decides whether an absent map is fatal).
pub fn superclass_map_from_swc(path: &Path) -> Result<HashMap<String, String>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(superclass_map_from_library_swf(bytes))
}

/// Merge `other` into `map` (first entry wins, mirroring catalog
/// precedence: playerglobal before framework libraries).
pub fn merge_superclass_maps<S: BuildHasher>(
    map: &mut HashMap<String, String, S>,
    other: HashMap<String, String, S>,
) {
    for (class, sup) in other {
        map.entry(class).or_insert(sup);
    }
}

/// Resolved `(key, value)` pairs of one metadata entry (`None` where a
/// pool index is 0 or unresolvable).
type MetadataItems = [(Option<String>, Option<String>)];

/// Walk every script-trait metadata entry named `metadata_name` in one
/// `library.swf` image, invoking `visit(class, items)` with the dotted
/// class and its resolved `(key, value)` item pairs (`None` where a pool
/// index is 0 or unresolvable). Shared by the value map
/// ([`class_metadata_map_from_library_swf`]) and the presence reader
/// ([`class_metadata_presence_from_library_swf`]); bare metadata such as
/// `[Mixin]` carries no items and is invisible to the value map.
pub(crate) fn for_each_class_metadata(
    swf_bytes: &[u8],
    metadata_name: &str,
    visit: &mut dyn FnMut(&str, &MetadataItems),
) {
    let Ok(dec) = flex_swf::limits::decompress_swf_checked(swf_bytes) else {
        return;
    };
    let Ok(movie) = swf::parse_swf(&dec) else {
        return;
    };
    let pool_str = |pool: &swf::avm2::types::ConstantPool,
                    index: swf::avm2::types::Index<String>|
     -> Option<String> {
        if index.0 == 0 {
            return None;
        }
        let raw = pool.strings.get(usize::try_from(index.0).ok()? - 1)?;
        Some(String::from_utf8_lossy(raw).into_owned())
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
        let pool = &abc.constant_pool;
        for script in &abc.scripts {
            for trait_ref in &script.traits {
                let Some(class) = dotted_multiname(pool, trait_ref.name) else {
                    continue;
                };
                for index in &trait_ref.metadata {
                    let Some(entry) = abc.metadata.get(index.0 as usize) else {
                        continue;
                    };
                    if pool_str(pool, entry.name).as_deref() != Some(metadata_name) {
                        continue;
                    }
                    let items: Vec<(Option<String>, Option<String>)> = entry
                        .items
                        .iter()
                        .map(|item| (pool_str(pool, item.key), pool_str(pool, item.value)))
                        .collect();
                    visit(&class, &items);
                }
            }
        }
    }
}

/// Class-level metadata values from one `library.swf` image: dotted class
/// → metadata item value, for traits carrying `metadata_name` on their
/// script trait. `key` selects a named item (`implementation="…"`); `None`
/// takes the first positional (unnamed) item. First entry wins.
#[must_use]
pub fn class_metadata_map_from_library_swf(
    swf_bytes: &[u8],
    metadata_name: &str,
    key: Option<&str>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for_each_class_metadata(swf_bytes, metadata_name, &mut |class, items| {
        let value = match key {
            Some(want) => items
                .iter()
                .find(|(item_key, _)| item_key.as_deref() == Some(want))
                .and_then(|(_, item_value)| item_value.clone()),
            None => items
                .iter()
                .find(|(item_key, _)| item_key.as_ref().is_none_or(String::is_empty))
                .and_then(|(_, item_value)| item_value.clone()),
        };
        if let Some(value) = value {
            map.entry(class.to_string()).or_insert(value);
        }
    });
    map
}

/// Dotted classes carrying a `metadata_name` entry on their script trait
/// in one `library.swf` image (presence only, item values ignored) —
/// the reader for bare metadata such as `[Mixin]`, which the value map
/// cannot see. Undecodable payloads yield an empty set, never an error.
#[must_use]
pub fn class_metadata_presence_from_library_swf(
    swf_bytes: &[u8],
    metadata_name: &str,
) -> HashSet<String> {
    let mut classes = HashSet::new();
    for_each_class_metadata(swf_bytes, metadata_name, &mut |class, _items| {
        classes.insert(class.to_string());
    });
    classes
}

/// Dotted classes carrying `[Mixin]` metadata in one `library.swf`
/// image (see [`class_metadata_presence_from_library_swf`]).
#[must_use]
pub fn mixin_classes_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    class_metadata_presence_from_library_swf(swf_bytes, "Mixin")
}

/// [`class_metadata_map_from_library_swf`] over a `.swc` file path.
pub fn class_metadata_map_from_swc(
    path: &Path,
    metadata_name: &str,
    key: Option<&str>,
) -> Result<HashMap<String, String>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(class_metadata_map_from_library_swf(
        bytes,
        metadata_name,
        key,
    ))
}

/// [`class_metadata_presence_from_library_swf`] over a `.swc` path.
pub fn class_metadata_presence_from_swc(
    path: &Path,
    metadata_name: &str,
) -> Result<HashSet<String>, ChainsError> {
    let archive = crate::SwcArchive::open(path).map_err(|err| ChainsError::Io(err.to_string()))?;
    let bytes = archive
        .library_bytes(crate::LIBRARY_SWF)
        .ok_or_else(|| ChainsError::Archive(format!("{}: no library.swf", path.display())))?;
    Ok(class_metadata_presence_from_library_swf(
        bytes,
        metadata_name,
    ))
}

/// Dotted classes carrying `[Mixin]` metadata in one `.swc` (see
/// [`class_metadata_presence_from_swc`]).
pub fn mixin_classes_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    class_metadata_presence_from_swc(path, "Mixin")
}

/// `[AccessibilityClass(implementation="…")]` values by dotted class.
#[must_use]
pub fn accessibility_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    class_metadata_map_from_library_swf(swf_bytes, "AccessibilityClass", Some("implementation"))
}

/// `[ResourceBundle("…")]` names by dotted class.
#[must_use]
pub fn resource_bundle_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    class_metadata_map_from_library_swf(swf_bytes, "ResourceBundle", None)
}

/// Single hop: dotted super of a dotted class (`None` for unknown roots).
#[must_use]
pub fn dotted_super<S: BuildHasher>(
    map: &HashMap<String, String, S>,
    class: &str,
) -> Option<String> {
    map.get(class).cloned()
}

/// Full ancestor chain ending at `dotted_base`: most-ancestral-first,
/// `dotted_base` included. `None` when the base itself is unknown (the
/// emitter then falls back to its same-file walk).
///
/// The emitter composes this with its same-file prefix: for an app class
/// whose direct base resolves outside its own sources, the reference
/// `pushStaticScopesHelper` walk continues through the compiled
/// libraries, so the dance opens one scope per entry here (plus the
/// doubled direct-base resolution).
#[must_use]
pub fn ancestor_chain<S: BuildHasher>(
    map: &HashMap<String, String, S>,
    dotted_base: &str,
) -> Option<Vec<String>> {
    if !map.contains_key(dotted_base) {
        // `Object` (implicit or explicit root base) still opens its scope
        // slot in the chain accounting even though it has no super entry.
        if dotted_base == "Object" {
            return Some(vec!["Object".to_string()]);
        }
        return None;
    }
    let mut chain = vec![dotted_base.to_string()];
    let mut seen = std::collections::HashSet::from([dotted_base.to_string()]);
    let mut cursor = dotted_base.to_string();
    for _ in 0..256 {
        let Some(next) = map.get(&cursor).cloned() else {
            break;
        };
        if !seen.insert(next.clone()) {
            break;
        }
        chain.push(next.clone());
        if next == "Object" {
            break;
        }
        cursor = next;
    }
    chain.reverse();
    Some(chain)
}

/// Resolve one Ruffle multiname index to dot-form (`None` for index 0,
/// non-`QName` shapes and empty names).
pub(crate) fn dotted_multiname(
    pool: &swf::avm2::types::ConstantPool,
    index: swf::avm2::types::Index<swf::avm2::types::Multiname>,
) -> Option<String> {
    if index.0 == 0 {
        return None;
    }
    let entry = pool.multinames.get(usize::try_from(index.0).ok()? - 1)?;
    let swf::avm2::types::Multiname::QName { namespace, name } = entry else {
        return None;
    };
    if name.0 == 0 || namespace.0 == 0 {
        return None;
    }
    let uri = match pool
        .namespaces
        .get(usize::try_from(namespace.0).ok()? - 1)?
    {
        swf::avm2::types::Namespace::Package(s)
        | swf::avm2::types::Namespace::PackageInternal(s)
        | swf::avm2::types::Namespace::Protected(s)
        | swf::avm2::types::Namespace::StaticProtected(s)
        | swf::avm2::types::Namespace::Explicit(s)
        | swf::avm2::types::Namespace::Namespace(s) => {
            if s.0 == 0 {
                String::new()
            } else {
                String::from_utf8_lossy(pool.strings.get(usize::try_from(s.0).ok()? - 1)?)
                    .into_owned()
            }
        }
        swf::avm2::types::Namespace::Private(_) => return None,
    };
    let local =
        String::from_utf8_lossy(pool.strings.get(usize::try_from(name.0).ok()? - 1)?).into_owned();
    if local.is_empty() {
        return None;
    }
    if uri.is_empty() {
        Some(local)
    } else {
        Some(format!("{uri}.{local}"))
    }
}
