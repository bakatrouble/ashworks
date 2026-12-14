//! Class-level metadata maps harvested from compiled SWC
//! libraries: script-trait metadata values and presence by
//! dotted class name.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::chains::{ChainsError, dotted_multiname};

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
